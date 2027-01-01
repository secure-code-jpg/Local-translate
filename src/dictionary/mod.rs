#[cfg(test)]
mod benchmark;

use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::fs::File;
use std::io::{self, BufRead, BufReader, Read};
use std::os::unix::fs::FileExt;
use std::path::Path;

const MAX_FILE_BYTES: u64 = 32 * 1024 * 1024;
const MAX_RECORD_BYTES: usize = 64 * 1024;
const MAX_LOOKUP_BYTES: usize = 512 * 1024;
const MAX_CACHED_QUERIES: usize = 16;
const MAX_SUGGESTIONS: usize = 8;
const MAX_EXCEPTION_LINES: usize = 8192;
const MAX_BASE_FORMS: usize = 16;
const MAX_SENSES: usize = 256;
const MAX_ROWS: usize = 200_000;
pub const MAX_QUERY_BYTES: usize = 512;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Pos {
    Noun,
    Verb,
    Adjective,
    Adverb,
}

impl Pos {
    const ALL: [Self; 4] = [Self::Noun, Self::Verb, Self::Adjective, Self::Adverb];

    fn suffix(self) -> &'static str {
        ["noun", "verb", "adj", "adv"][self as usize]
    }

    fn from_code(code: &str) -> Option<Self> {
        match code {
            "n" => Some(Self::Noun),
            "v" => Some(Self::Verb),
            "a" | "s" => Some(Self::Adjective),
            "r" => Some(Self::Adverb),
            _ => None,
        }
    }

    pub fn label(self) -> &'static str {
        ["Noun", "Verb", "Adjective", "Adverb"][self as usize]
    }

    // WordNet's Morphy suffix rules. Candidate forms must exist in the index.
    fn rules(self) -> &'static [(&'static str, &'static str)] {
        match self {
            Self::Noun => &[
                ("s", ""),
                ("ses", "s"),
                ("xes", "x"),
                ("zes", "z"),
                ("ches", "ch"),
                ("shes", "sh"),
                ("men", "man"),
                ("ies", "y"),
            ],
            Self::Verb => &[
                ("s", ""),
                ("ies", "y"),
                ("es", "e"),
                ("es", ""),
                ("ed", "e"),
                ("ed", ""),
                ("ing", "e"),
                ("ing", ""),
            ],
            Self::Adjective => &[("er", ""), ("est", ""), ("er", "e"), ("est", "e")],
            Self::Adverb => &[],
        }
    }
}

pub struct Meaning {
    pub lemma: String,
    pub pos: Pos,
    pub definition: String,
    pub examples: Vec<String>,
    pub synonyms: Vec<String>,
    pub antonyms: Vec<String>,
}

struct Entry {
    query: String,
    meanings: Vec<Meaning>,
    record_bytes: usize,
}

pub struct WordNet {
    parts: [Part; 4],
    recent: VecDeque<Entry>,
}

impl WordNet {
    pub fn open(path: &Path) -> io::Result<Self> {
        let [noun, verb, adj, adv] = Pos::ALL.map(|pos| Part::open(path, pos));
        Ok(Self {
            parts: [noun?, verb?, adj?, adv?],
            recent: VecDeque::new(),
        })
    }

    pub fn installed() -> io::Result<Self> {
        let path = if Path::new("/.flatpak-info").exists() {
            "/app/share/local-translate/wordnet-2026"
        } else {
            "assets/wordnet-2026"
        };
        Self::open(Path::new(path))
    }

    pub fn search(&mut self, query: &str) -> (Vec<String>, io::Result<&[Meaning]>) {
        let query = key(query);
        let suggestions = self
            .prefix(&query, MAX_SUGGESTIONS)
            .into_iter()
            .map(|word| word.replace('_', " "))
            .collect();
        (suggestions, self.lookup_key(query))
    }

    #[cfg(test)]
    pub fn suggest(&self, query: &str, limit: usize) -> Vec<&str> {
        self.prefix(&key(query), limit.min(MAX_SUGGESTIONS))
    }

    fn prefix(&self, query: &str, limit: usize) -> Vec<&str> {
        if query.is_empty() || limit == 0 {
            return Vec::new();
        }
        let mut words = Vec::with_capacity(limit);
        for part in &self.parts {
            let start = part.lower_bound(query);
            for row in start..part.len() {
                let lemma = part.lemma(row);
                if !lemma.starts_with(query) {
                    break;
                }
                if let Err(slot) = words.binary_search(&lemma) {
                    if slot == limit {
                        break;
                    }
                    if words.len() == limit {
                        words.pop();
                    }
                    words.insert(slot, lemma);
                }
            }
        }
        words
    }

    pub fn corrections(&self, query: &str) -> Vec<String> {
        const MAX_LEN: usize = 24;
        let query = key(query);
        let word = query.as_bytes();
        let len = word.len();
        let mut hits = Vec::new();
        if !(3..=MAX_LEN).contains(&len) || !word.iter().all(u8::is_ascii_lowercase) {
            return hits;
        }
        // Probe one-edit variants against the existing sorted indexes. No
        // second vocabulary or full dictionary scan on a failed lookup.
        let mut probe = |bytes: &[u8]| {
            if let Ok(candidate) = std::str::from_utf8(bytes)
                && self.parts.iter().any(|part| part.find(candidate).is_some())
                && !hits.iter().any(|hit| hit == candidate)
            {
                hits.push(candidate.to_owned());
            }
            hits.len() == 5
        };
        let mut buf = [0; MAX_LEN + 1];
        buf[..len].copy_from_slice(word);
        for i in 1..len {
            buf.swap(i - 1, i);
            if probe(&buf[..len]) {
                return hits;
            }
            buf.swap(i - 1, i);
        }
        for i in 0..=len {
            buf[..i].copy_from_slice(&word[..i]);
            if i < len {
                buf[i..len - 1].copy_from_slice(&word[i + 1..]);
                if probe(&buf[..len - 1]) {
                    return hits;
                }
                buf[i + 1..len].copy_from_slice(&word[i + 1..]);
                for letter in b'a'..=b'z' {
                    buf[i] = letter;
                    if letter != word[i] && probe(&buf[..len]) {
                        return hits;
                    }
                }
            }
            buf[i + 1..=len].copy_from_slice(&word[i..]);
            for letter in b'a'..=b'z' {
                buf[i] = letter;
                if probe(&buf[..=len]) {
                    return hits;
                }
            }
        }
        hits
    }

    #[cfg(test)]
    pub fn lookup(&mut self, query: &str) -> io::Result<&[Meaning]> {
        self.lookup_key(key(query))
    }

    fn lookup_key(&mut self, query: Cow<'_, str>) -> io::Result<&[Meaning]> {
        if query.is_empty() {
            return Ok(&[]);
        }
        if let Some(position) = self.recent.iter().position(|entry| entry.query == query) {
            self.recent.make_contiguous()[..=position].rotate_right(1);
        } else {
            let entry = self.collect_meanings(query.into_owned())?;
            // Limit both the number of queries and the total records they expand.
            let mut bytes = entry.record_bytes
                + self
                    .recent
                    .iter()
                    .map(|entry| entry.record_bytes)
                    .sum::<usize>();
            while self.recent.len() >= MAX_CACHED_QUERIES || bytes > MAX_LOOKUP_BYTES {
                let Some(old) = self.recent.pop_back() else {
                    break;
                };
                bytes -= old.record_bytes;
            }
            self.recent.push_front(entry);
        }
        Ok(&self.recent[0].meanings)
    }

    fn collect_meanings(&self, query: String) -> io::Result<Entry> {
        let mut meanings = Vec::new();
        let mut budget = MAX_LOOKUP_BYTES;
        let mut record = Vec::new();
        let mut related = Vec::new();
        let mut rows = Vec::new();
        let mut candidate = String::new();
        for pos in Pos::ALL {
            let part = &self.parts[pos as usize];
            rows.clear();
            let mut add = |word: &str| {
                if let Some(row) = part.find(word)
                    && !rows.contains(&row)
                {
                    rows.push(row);
                }
            };
            add(&query);
            if let Some(forms) = part.exceptions.get(&query) {
                for form in forms {
                    add(form);
                }
            } else {
                for (suffix, replacement) in pos.rules() {
                    if let Some(stem) = query.strip_suffix(suffix) {
                        if replacement.is_empty() {
                            add(stem);
                        } else {
                            candidate.clear();
                            candidate.push_str(stem);
                            candidate.push_str(replacement);
                            add(&candidate);
                        }
                    }
                }
            }
            for &row in &rows {
                let lemma = part.lemma(row);
                for &sense in part.senses(row) {
                    if meanings.len() >= MAX_SENSES {
                        return Err(invalid("too many senses"));
                    }
                    let synset = part.synset(sense as usize, pos, &mut record, &mut budget)?;
                    meanings.push(self.meaning(pos, lemma, synset, &mut related, &mut budget)?);
                }
            }
        }
        Ok(Entry {
            query,
            meanings,
            record_bytes: MAX_LOOKUP_BYTES - budget,
        })
    }

    fn meaning(
        &self,
        pos: Pos,
        lemma: &str,
        synset: Synset<'_>,
        related: &mut Vec<u8>,
        budget: &mut usize,
    ) -> io::Result<Meaning> {
        let member_matches = |word: &str| word.eq_ignore_ascii_case(lemma) || key(word) == lemma;
        let display_lemma = synset
            .words
            .iter()
            .copied()
            .find(|word| member_matches(word))
            .ok_or_else(|| invalid("lemma missing from synset"))?;
        let mut antonyms = BTreeSet::new();
        for link in synset.antonyms {
            if link.source != 0 && !member_matches(synset.words[link.source - 1]) {
                continue;
            }
            let part = &self.parts[link.pos as usize];
            let target = part.synset(
                record_id(&part.records, link.offset)?,
                link.pos,
                related,
                budget,
            )?;
            if link.target == 0 {
                antonyms.extend(target.words.into_iter().map(str::to_owned));
            } else {
                antonyms.insert(
                    target
                        .words
                        .get(link.target - 1)
                        .ok_or_else(|| invalid("invalid target member"))?
                        .to_string(),
                );
            }
        }
        let mut gloss = synset.gloss.split("; \"");
        let definition = gloss.next().unwrap_or_default().to_owned();
        let examples = gloss
            .map(|example| example.trim_end_matches('"').to_owned())
            .collect();
        Ok(Meaning {
            lemma: display_lemma.to_owned(),
            pos,
            definition,
            examples,
            synonyms: synset
                .words
                .into_iter()
                .filter(|word| !member_matches(word))
                .map(str::to_owned)
                .collect(),
            antonyms: antonyms.into_iter().collect(),
        })
    }
}

fn key(query: &str) -> Cow<'_, str> {
    if query.len() > MAX_QUERY_BYTES || query.contains('\0') {
        return Cow::Borrowed("");
    }
    if query.is_ascii()
        && !query
            .bytes()
            .any(|byte| byte.is_ascii_uppercase() || byte.is_ascii_whitespace() || byte == 0x0b)
        && !query.starts_with('_')
        && !query.ends_with('_')
        && !query.contains("__")
    {
        return Cow::Borrowed(query);
    }
    let mut key = String::with_capacity(query.len());
    for word in query
        .split(|c: char| c == '_' || c.is_whitespace())
        .filter(|word| !word.is_empty())
    {
        if !key.is_empty() {
            key.push('_');
        }
        key.push_str(word);
    }
    if key.is_ascii() {
        key.make_ascii_lowercase();
        Cow::Owned(key)
    } else {
        Cow::Owned(key.to_lowercase())
    }
}

// Each row ends at the next pair of offsets. The final row is a sentinel.
struct Row {
    lemma: u32,
    sense: u32,
}

struct Part {
    lemmas: String,
    rows: Box<[Row]>,
    starts: [u32; 257],
    senses: Box<[u32]>,
    data: File,
    records: Box<[u32]>,
    exceptions: BTreeMap<String, Vec<String>>,
}

impl Part {
    fn open(path: &Path, pos: Pos) -> io::Result<Self> {
        let suffix = pos.suffix();
        let data = File::open(path.join(format!("data.{suffix}")))?;
        let records = record_offsets(&data, data.metadata()?.len())?;
        let index = read(&path.join(format!("index.{suffix}")))?;
        let mut rows = Vec::new();
        let mut lemmas = String::new();
        let mut senses = Vec::new();
        let mut previous = "";
        // Both arrays have fewer elements than bytes in the 32 MiB index.
        for line in index.lines() {
            if line.starts_with(' ') || line.is_empty() {
                continue;
            }
            let (lemma, offsets) = index_entry(line, pos)?;
            if previous >= lemma
                || lemma.len() > MAX_QUERY_BYTES
                || rows.len() >= MAX_ROWS
                || lemma.contains('\0')
            {
                return Err(invalid("invalid or unsorted lemma index"));
            }
            previous = lemma;
            rows.push(Row {
                lemma: lemmas.len() as u32,
                sense: senses.len() as u32,
            });
            lemmas.push_str(lemma);
            for offset in offsets {
                let id = record_id(&records, offset?)?;
                senses.push(id as u32);
            }
        }
        drop(index);
        if rows.is_empty() {
            return Err(invalid("empty lemma index"));
        }
        rows.push(Row {
            lemma: lemmas.len() as u32,
            sense: senses.len() as u32,
        });
        lemmas.shrink_to_fit();
        // UTF-8 byte order matches str ordering. Index the first byte so
        // exact and prefix searches only visit the matching range.
        let starts = std::array::from_fn(|byte| {
            rows[..rows.len() - 1]
                .partition_point(|row| (lemmas.as_bytes()[row.lemma as usize] as usize) < byte)
                as u32
        });
        let mut exceptions: BTreeMap<String, Vec<String>> = BTreeMap::new();
        for (number, line) in read(&path.join(format!("{suffix}.exc")))?
            .lines()
            .enumerate()
        {
            if number >= MAX_EXCEPTION_LINES || line.len() > MAX_QUERY_BYTES || line.contains('\0')
            {
                return Err(invalid("excessive exception data"));
            }
            let mut words = line.split_ascii_whitespace();
            if let Some(form) = words.next() {
                let forms = exceptions
                    .entry(key(form).into_owned())
                    .or_insert_with(|| Vec::with_capacity(1));
                let count = forms.len();
                for base in words {
                    if forms.len() >= MAX_BASE_FORMS {
                        return Err(invalid("too many exception forms"));
                    }
                    forms.push(key(base).into_owned());
                }
                if forms.len() == count {
                    return Err(invalid("exception without base form"));
                }
            }
        }
        Ok(Self {
            lemmas,
            rows: rows.into_boxed_slice(),
            starts,
            senses: senses.into_boxed_slice(),
            data,
            records,
            exceptions,
        })
    }

    fn len(&self) -> usize {
        self.rows.len() - 1
    }

    fn lemma(&self, row: usize) -> &str {
        &self.lemmas[self.rows[row].lemma as usize..self.rows[row + 1].lemma as usize]
    }

    fn senses(&self, row: usize) -> &[u32] {
        &self.senses[self.rows[row].sense as usize..self.rows[row + 1].sense as usize]
    }

    fn lower_bound(&self, query: &str) -> usize {
        let Some(&first) = query.as_bytes().first() else {
            return 0;
        };
        let mut start = self.starts[first as usize] as usize;
        let mut end = self.starts[first as usize + 1] as usize;
        while start < end {
            let mid = start.midpoint(end);
            if self.lemma(mid) < query {
                start = mid + 1;
            } else {
                end = mid;
            }
        }
        start
    }

    fn find(&self, query: &str) -> Option<usize> {
        let row = self.lower_bound(query);
        (row < self.len() && self.lemma(row) == query).then_some(row)
    }

    fn synset<'a>(
        &self,
        id: usize,
        pos: Pos,
        buffer: &'a mut Vec<u8>,
        budget: &mut usize,
    ) -> io::Result<Synset<'a>> {
        let offset = self.records[id];
        let size = (self.records[id + 1] - offset) as usize;
        *budget = budget
            .checked_sub(size)
            .ok_or_else(|| invalid("lookup exceeds byte limit"))?;
        if size > buffer.len() {
            buffer.resize(size, 0);
        }
        let record = &mut buffer[..size];
        self.data.read_exact_at(record, u64::from(offset))?;
        let line = std::str::from_utf8(record).map_err(|_| invalid("invalid UTF-8 in record"))?;
        parse_synset(line, offset as usize, pos)
    }
}

fn record_id(records: &[u32], offset: usize) -> io::Result<usize> {
    let offset = u32::try_from(offset).map_err(|_| invalid("synset offset too large"))?;
    records[..records.len() - 1]
        .binary_search(&offset)
        .map_err(|_| invalid("offset must point to a synset"))
}

fn record_offsets(data: impl Read, len: u64) -> io::Result<Box<[u32]>> {
    if len > MAX_FILE_BYTES {
        return Err(invalid("WordNet file is too large"));
    }
    let mut reader = BufReader::with_capacity(MAX_RECORD_BYTES, data);
    let mut records = Vec::new();
    let mut line = String::new();
    let mut offset = 0;
    while offset < len {
        line.clear();
        let size = reader
            .by_ref()
            .take(MAX_RECORD_BYTES as u64 + 1)
            .read_line(&mut line)?;
        if size == 0 || size > MAX_RECORD_BYTES || size as u64 > len - offset || line.contains('\0')
        {
            return Err(invalid("invalid WordNet record size"));
        }
        if line == "\n" && offset + size as u64 == len {
            break;
        }
        if line.starts_with(' ') && !records.is_empty() {
            return Err(invalid("unexpected header inside WordNet records"));
        }
        if !line.starts_with(' ') {
            if records.len() >= MAX_ROWS
                || number(line.split_ascii_whitespace().next())? != offset as usize
            {
                return Err(invalid("synset offset does not match data"));
            }
            records.push(offset as u32);
        }
        offset += size as u64;
    }
    records.push(offset as u32);
    Ok(records.into_boxed_slice())
}

fn parse_synset(line: &str, offset: usize, pos: Pos) -> io::Result<Synset<'_>> {
    let (fields, gloss) = line
        .split_once('|')
        .ok_or_else(|| invalid("missing synset gloss"))?;
    let mut fields = fields.split_ascii_whitespace();
    if number(fields.next())? != offset
        || Pos::from_code(fields.nth(1).unwrap_or_default()) != Some(pos)
    {
        return Err(invalid("invalid synset offset or part of speech"));
    }
    let count = hex(fields.next())?;
    if count == 0 || count > 255 {
        return Err(invalid("invalid synset member count"));
    }
    let mut words = Vec::with_capacity(count);
    for _ in 0..count {
        let word = fields
            .next()
            .ok_or_else(|| invalid("missing synset member"))?;
        hex(fields.next())?;
        words.push(if pos == Pos::Adjective {
            ["(a)", "(p)", "(ip)"]
                .iter()
                .find_map(|marker| word.strip_suffix(marker))
                .unwrap_or(word)
        } else {
            word
        });
    }
    let count = number(fields.next())?;
    let mut antonyms = Vec::new();
    for _ in 0..count {
        let kind = fields.next().ok_or_else(|| invalid("missing relation"))?;
        let offset = number(fields.next())?;
        let pos = fields
            .next()
            .and_then(Pos::from_code)
            .ok_or_else(|| invalid("invalid relation part of speech"))?;
        let slots = hex(fields.next())?;
        let (source, target) = (slots >> 8, slots & 255);
        if source > words.len() || (source == 0) != (target == 0) {
            return Err(invalid("invalid relation member"));
        }
        if kind == "!" {
            antonyms.push(Link {
                offset,
                pos,
                source,
                target,
            });
        }
    }
    Ok(Synset {
        words,
        gloss: gloss.trim(),
        antonyms,
    })
}

struct Synset<'a> {
    words: Vec<&'a str>,
    gloss: &'a str,
    antonyms: Vec<Link>,
}

struct Link {
    offset: usize,
    pos: Pos,
    source: usize,
    target: usize,
}

fn index_entry(
    line: &str,
    pos: Pos,
) -> io::Result<(&str, impl Iterator<Item = io::Result<usize>>)> {
    let mut fields = line.split_ascii_whitespace();
    let lemma = fields.next().ok_or_else(|| invalid("missing lemma"))?;
    if fields.next().and_then(Pos::from_code) != Some(pos) {
        return Err(invalid("invalid index part of speech"));
    }
    let count = number(fields.next())?;
    let symbols = number(fields.next())?;
    if count == 0 || count > MAX_SENSES || symbols > 32 {
        return Err(invalid("invalid index counts"));
    }
    if number(fields.nth(symbols))? != count {
        return Err(invalid("inconsistent sense count"));
    }
    number(fields.next())?; // Tagged sense count.
    if fields.clone().count() != count {
        return Err(invalid("incorrect synset count"));
    }
    Ok((lemma, fields.map(|field| number(Some(field)))))
}

fn read(path: &Path) -> io::Result<String> {
    let file = File::open(path)?;
    let len = file.metadata()?.len();
    if len > MAX_FILE_BYTES {
        return Err(invalid("WordNet file is too large"));
    }
    let mut bytes = Vec::with_capacity(len as usize);
    file.take(MAX_FILE_BYTES + 1).read_to_end(&mut bytes)?;
    if bytes.len() as u64 > MAX_FILE_BYTES {
        return Err(invalid("WordNet file is too large"));
    }
    String::from_utf8(bytes).map_err(|_| invalid("invalid UTF-8 in WordNet file"))
}

fn number(field: Option<&str>) -> io::Result<usize> {
    field
        .and_then(|field| field.parse().ok())
        .ok_or_else(|| invalid("invalid decimal field"))
}

fn hex(field: Option<&str>) -> io::Result<usize> {
    field
        .and_then(|field| usize::from_str_radix(field, 16).ok())
        .ok_or_else(|| invalid("invalid hexadecimal field"))
}

fn invalid(message: &'static str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_bad_record_offsets_and_counts() {
        assert!(record_offsets(&b"0 ok\n"[..], MAX_FILE_BYTES + 1).is_err());
        assert!(record_offsets(&b"0 ok\n"[..], 6).is_err());
        assert!(record_offsets(&b"0 \xff\n"[..], 4).is_err());
        assert!(record_offsets(&b"1 abc\n"[..], 6).is_err());
        let too_long = vec![b'a'; MAX_RECORD_BYTES + 1];
        assert!(record_offsets(too_long.as_slice(), too_long.len() as u64).is_err());
        assert_eq!(record_id(&[12, 48, 68], 48).ok(), Some(1));
        for offset in [0, 13, 68, usize::MAX] {
            assert!(record_id(&[12, 48, 68], offset).is_err());
        }
        assert!(index_entry("word n 2 0 2 0 00000001", Pos::Noun).is_err());
        assert!(index_entry("word n 1 0 1 0 00000001", Pos::Verb).is_err());
        assert!(
            parse_synset(
                "00000000 00 a 01 happy 0 001 ! 00001000 a 0201 | definition",
                0,
                Pos::Adjective
            )
            .is_err()
        );
    }

    #[test]
    fn normalized_keys_are_bounded_and_unicode_aware() {
        assert!(matches!(key("ice_cream"), Cow::Borrowed(_)));
        assert_eq!(key(" ___ICY\u{2003}__Café "), "icy_café");
        assert_eq!(key("ΟΣ"), "ος");
        assert_eq!(key("a\u{b}b"), "a_b");
        assert_eq!(key("İ"), "i\u{307}");
        assert!(key("bad\0word").is_empty());
        assert_eq!(key(&"é".repeat(256)).len(), MAX_QUERY_BYTES);
        assert!(key(&"é".repeat(257)).is_empty());
    }

    #[test]
    #[ignore = "prepare the pinned dataset with tools/prepare-wordnet.sh"]
    fn published_wordnet_lookup() -> io::Result<()> {
        let mut dictionary = WordNet::open(Path::new("assets/wordnet-2026"))?;
        let banks = dictionary.lookup("BANKS")?;
        assert!(
            banks
                .iter()
                .any(|entry| entry.lemma == "bank" && entry.definition.contains("financial"))
        );
        assert!(
            banks
                .iter()
                .any(|entry| entry.lemma == "bank" && entry.definition.contains("body of water"))
        );
        assert!(
            dictionary
                .lookup("mice")?
                .iter()
                .any(|entry| entry.lemma == "mouse")
        );
        assert!(!dictionary.lookup("ice cream")?.is_empty());
        assert!(dictionary.suggest("ice cr", 8).contains(&"ice_cream"));
        for typo in ["hapy", "happyy", "happx", "hapyp"] {
            assert!(
                dictionary
                    .corrections(typo)
                    .iter()
                    .any(|hit| hit == "happy"),
                "{typo}"
            );
        }

        let happy = dictionary.lookup("happy")?;
        assert!(
            happy
                .iter()
                .any(|entry| entry.antonyms.iter().any(|term| term == "unhappy"))
        );
        let resilient = dictionary.lookup("resilient")?;
        assert!(resilient.iter().any(|entry| {
            entry.pos == Pos::Adjective
                && entry.synonyms.iter().any(|term| term == "springy")
                && entry
                    .examples
                    .iter()
                    .any(|example| example.contains("seasoned hickory"))
        }));
        assert!(dictionary.lookup("zzzxxyynovv")?.is_empty());
        assert!(
            dictionary
                .lookup(&"x".repeat(MAX_QUERY_BYTES + 1))?
                .is_empty()
        );
        assert!(dictionary.lookup("unterminated\0query")?.is_empty());
        assert_eq!(
            dictionary.suggest("ice cr", 8),
            dictionary.suggest("ICE__CR", 8)
        );
        assert!(
            dictionary
                .lookup("ice\u{2003}Cream")?
                .iter()
                .any(|entry| entry.lemma == "ice_cream")
        );
        for number in 0..50 {
            dictionary.lookup(&format!("zzzz-{number}"))?;
        }
        assert_eq!(dictionary.recent.len(), MAX_CACHED_QUERIES);
        assert!(
            dictionary
                .recent
                .iter()
                .map(|entry| entry.record_bytes)
                .sum::<usize>()
                <= MAX_LOOKUP_BYTES
        );
        Ok(())
    }
}
