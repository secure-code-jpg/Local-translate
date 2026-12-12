use std::collections::{BTreeMap, BTreeSet};
use std::fs::File;
use std::io::{self, Read};
use std::path::Path;

const MAX_FILE_BYTES: u64 = 32 * 1024 * 1024;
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

pub struct Meaning<'a> {
    pub lemma: &'a str,
    pub pos: Pos,
    pub definition: &'a str,
    pub examples: Vec<&'a str>,
    pub synonyms: Vec<&'a str>,
    pub antonyms: Vec<&'a str>,
}

pub struct WordNet {
    parts: [Part; 4],
}

impl WordNet {
    pub fn open(path: &Path) -> io::Result<Self> {
        let [noun, verb, adj, adv] = Pos::ALL.map(|pos| Part::open(path, pos));
        Ok(Self {
            parts: [noun?, verb?, adj?, adv?],
        })
    }

    pub fn installed() -> io::Result<Self> {
        let path = if Path::new("/.flatpak-info").exists() {
            "/app/share/local-translate/wordnet-2025"
        } else {
            "assets/wordnet-2025"
        };
        Self::open(Path::new(path))
    }

    pub fn suggest(&self, query: &str, limit: usize) -> Vec<&str> {
        let query = key(query);
        if query.is_empty() || limit == 0 {
            return Vec::new();
        }
        let mut words = BTreeSet::new();
        for part in &self.parts {
            let start = part
                .rows
                .partition_point(|&offset| part.lemma(offset) < query.as_str());
            words.extend(
                part.rows[start..]
                    .iter()
                    .map(|&offset| part.lemma(offset))
                    .take_while(|lemma| lemma.starts_with(&query))
                    .take(limit),
            );
        }
        words.into_iter().take(limit).collect()
    }

    pub fn lookup(&self, query: &str) -> io::Result<Vec<Meaning<'_>>> {
        let query = key(query);
        let mut meanings = Vec::new();
        if query.is_empty() {
            return Ok(meanings);
        }
        for pos in Pos::ALL {
            let part = &self.parts[pos as usize];
            let mut rows = Vec::new();
            if let Some(exact) = part.find(&query) {
                rows.push(exact);
            }
            if let Some(forms) = part.exceptions.get(query.as_str()) {
                rows.extend(forms.iter().filter_map(|form| part.find(form)));
            } else {
                for (suffix, replacement) in pos.rules() {
                    if let Some(stem) = query.strip_suffix(suffix)
                        && let Some(row) = part.find(&format!("{stem}{replacement}"))
                    {
                        rows.push(row);
                    }
                }
            }
            let mut seen = BTreeSet::new();
            for row in rows.into_iter().filter(|row| seen.insert(*row)) {
                let (lemma, offsets) = index_entry(part.index_line(row)?, pos)?;
                for offset in offsets {
                    let synset = part.synset(offset?, pos)?;
                    meanings.push(self.meaning(pos, lemma, synset)?);
                }
            }
        }
        Ok(meanings)
    }

    fn meaning<'a>(
        &'a self,
        pos: Pos,
        lemma: &'a str,
        synset: Synset<'a>,
    ) -> io::Result<Meaning<'a>> {
        let member_matches = |word: &str| key(word) == lemma;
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
            let target = self.parts[link.pos as usize].synset(link.offset, link.pos)?;
            if link.target == 0 {
                antonyms.extend(target.words);
            } else {
                antonyms.insert(
                    *target
                        .words
                        .get(link.target - 1)
                        .ok_or_else(|| invalid("invalid target member"))?,
                );
            }
        }
        let mut gloss = synset.gloss.split("; \"");
        let definition = gloss.next().unwrap_or_default();
        let examples = gloss.map(|example| example.trim_end_matches('"')).collect();
        Ok(Meaning {
            lemma: display_lemma,
            pos,
            definition,
            examples,
            synonyms: synset
                .words
                .into_iter()
                .filter(|word| !member_matches(word))
                .collect(),
            antonyms: antonyms.into_iter().collect(),
        })
    }
}

fn key(query: &str) -> String {
    if query.len() > MAX_QUERY_BYTES {
        return String::new();
    }
    let mut key = String::new();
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
        key
    } else {
        key.to_lowercase()
    }
}

struct Part {
    index: String,
    rows: Box<[u32]>,
    data: String,
    exceptions: BTreeMap<String, Vec<String>>,
}

impl Part {
    fn open(path: &Path, pos: Pos) -> io::Result<Self> {
        let suffix = pos.suffix();
        let index = read(&path.join(format!("index.{suffix}")))?;
        let data = read(&path.join(format!("data.{suffix}")))?;
        let mut rows = Vec::new();
        let mut previous = "";
        let mut offset = 0;
        for line in index.split_inclusive('\n') {
            if !line.starts_with(' ') && !line.trim().is_empty() {
                let (lemma, offsets) = index_entry(line, pos)?;
                if previous >= lemma {
                    return Err(invalid("unsorted lemma index"));
                }
                for offset in offsets {
                    let offset = offset?;
                    let record = line_at(&data, offset)?;
                    if number(record.split_ascii_whitespace().next())? != offset {
                        return Err(invalid("synset offset does not match data"));
                    }
                }
                previous = lemma;
                rows.push(u32::try_from(offset).map_err(|_| invalid("index offset too large"))?);
            }
            offset += line.len();
        }
        if rows.is_empty() {
            return Err(invalid("empty lemma index"));
        }
        let mut exceptions: BTreeMap<String, Vec<String>> = BTreeMap::new();
        for line in read(&path.join(format!("{suffix}.exc")))?.lines() {
            let mut words = line.split_ascii_whitespace();
            if let Some(form) = words.next() {
                let forms = exceptions.entry(key(form)).or_default();
                let count = forms.len();
                forms.extend(words.map(key));
                if forms.len() == count {
                    return Err(invalid("exception without base form"));
                }
            }
        }
        Ok(Self {
            index,
            rows: rows.into_boxed_slice(),
            data,
            exceptions,
        })
    }

    fn lemma(&self, offset: u32) -> &str {
        // Offsets on this list come from the validated index.
        self.index[offset as usize..]
            .split_ascii_whitespace()
            .next()
            .unwrap_or_default()
    }

    fn find(&self, query: &str) -> Option<usize> {
        self.rows
            .binary_search_by(|&offset| self.lemma(offset).cmp(query))
            .ok()
            .map(|index| self.rows[index] as usize)
    }

    fn index_line(&self, offset: usize) -> io::Result<&str> {
        line_at(&self.index, offset)
    }

    fn synset(&self, offset: usize, pos: Pos) -> io::Result<Synset<'_>> {
        let (fields, gloss) = line_at(&self.data, offset)?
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
    if count == 0 || symbols > 32 {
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

fn line_at(text: &str, offset: usize) -> io::Result<&str> {
    if offset != 0 && text.as_bytes().get(offset - 1) != Some(&b'\n') {
        return Err(invalid("offset must point to a whole line"));
    }
    text.get(offset..)
        .and_then(|tail| tail.lines().next())
        .ok_or_else(|| invalid("offset outside WordNet file"))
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
        assert!(line_at("12\n34\n", 1).is_err());
        assert!(line_at("12\n34\n", usize::MAX).is_err());
        assert!(index_entry("word n 2 0 2 0 00000001", Pos::Noun).is_err());
        assert!(index_entry("word n 1 0 1 0 00000001", Pos::Verb).is_err());
        let part = Part {
            index: String::new(),
            rows: Box::default(),
            data: "00000000 00 a 01 happy 0 001 ! 00001000 a 0201 | definition".into(),
            exceptions: BTreeMap::new(),
        };
        assert!(part.synset(0, Pos::Adjective).is_err());
    }

    #[test]
    #[ignore = "prepare the pinned dataset with tools/prepare-wordnet.sh"]
    fn published_wordnet_lookup() -> io::Result<()> {
        let dictionary = WordNet::open(Path::new("assets/wordnet-2025"))?;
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

        let happy = dictionary.lookup("happy")?;
        assert!(
            happy
                .iter()
                .any(|entry| entry.antonyms.contains(&"unhappy"))
        );
        let resilient = dictionary.lookup("resilient")?;
        assert!(resilient.iter().any(|entry| {
            entry.pos == Pos::Adjective
                && entry.synonyms.contains(&"springy")
                && entry
                    .examples
                    .iter()
                    .any(|example| example.contains("seasoned hickory"))
        }));
        assert!(dictionary.lookup("zzzxxyynovv")?.is_empty());
        Ok(())
    }
}
