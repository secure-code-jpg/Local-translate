//! Release dictionary measurements with the prepared WordNet files.
use super::*;
use std::hint::black_box;
use std::time::Instant;

#[test]
#[ignore = "requires the prepared WordNet files"]
fn workload() -> io::Result<()> {
    let start = Instant::now();
    let mut index = WordNet::installed()?;
    println!("open {}", start.elapsed().as_nanos());
    let start = Instant::now();
    assert!(!index.lookup("train")?.is_empty());
    println!("first {}", start.elapsed().as_nanos());
    if let Ok(memory) = std::fs::read_to_string("/proc/self/smaps_rollup")
        && let Some(pss) = memory.lines().find(|line| line.starts_with("Pss:"))
    {
        println!("{pss}");
    }

    let root = Path::new("assets/wordnet-2025");
    let nouns = read(&root.join("index.noun"))?;
    let lemmas: Vec<_> = nouns
        .lines()
        .filter(|line| !line.starts_with(' '))
        .filter_map(|line| line.split_ascii_whitespace().next())
        .take(200_000)
        .collect();
    assert!(lemmas.len() >= 1000);
    let valid: Vec<_> = (0..1000)
        .map(|step| lemmas[step * lemmas.len() / 1000])
        .collect();
    let exceptions = read(&root.join("noun.exc"))?;
    let inflections: Vec<_> = exceptions
        .lines()
        .filter_map(|line| line.split_ascii_whitespace().next())
        .take(8192)
        .collect::<BTreeSet<_>>()
        .into_iter()
        .take(1000)
        .collect();
    let unknown: Vec<_> = (0..1000)
        .map(|number| format!("zzzznotaword{number}"))
        .collect();
    let limit = "a".repeat(MAX_QUERY_BYTES);
    let oversized = "字".repeat(20_000);
    let malformed = [
        limit.as_str(),
        &oversized,
        "\0a",
        "\u{2003}___ ",
        "z\u{fffd}z",
    ];
    let forms = [
        "mice", "children", "went", "banks", "running", "cities", "better", "men", "boxes",
        "studies",
    ];
    for (label, queries) in [
        ("repeat", vec!["train"; 1000]),
        ("valid", valid),
        ("unknown", unknown.iter().map(String::as_str).collect()),
        ("inflected", inflections),
        ("forms", forms.into_iter().cycle().take(1000).collect()),
        (
            "invalid",
            malformed.into_iter().cycle().take(1000).collect(),
        ),
    ] {
        assert_eq!(queries.len(), 1000);
        let mut hits = 0;
        let start = Instant::now();
        for query in queries {
            hits += usize::from(!black_box(index.lookup(black_box(query))?).is_empty());
        }
        println!("{label} {} {hits}", start.elapsed().as_nanos());
        match label {
            "repeat" | "valid" | "forms" | "inflected" => assert_eq!(hits, 1000),
            "unknown" | "invalid" => assert_eq!(hits, 0),
            _ => {}
        }
    }

    let start = Instant::now();
    let prefixes = [
        "i",
        "ic",
        "ice",
        "ice ",
        "ice c",
        "ice cr",
        "ice cre",
        "ice crea",
        "ice cream",
        "ice cr",
    ];
    for query in prefixes.into_iter().cycle().take(1000) {
        black_box(index.suggest(black_box(query), 8));
        black_box(index.lookup(black_box(query))?);
    }
    println!("typing {}", start.elapsed().as_nanos());
    Ok(())
}
