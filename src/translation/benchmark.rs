use std::io;
use std::time::Instant;

use super::{Engine, Job, Route, State};
use crate::dictionary::WordNet;
use crate::languages::{DUTCH, ENGLISH, GERMAN};

pub fn run(check_offline: bool) -> io::Result<()> {
    let job = Job::new(Default::default());
    let route = Route {
        source: DUTCH,
        target: ENGLISH,
    };
    let mut start = Instant::now();
    let mut engine = Engine::start(DUTCH, ENGLISH)?;
    for (sample, source) in [
        ("cold", "De volgende trein vertrekt om 14:35."),
        ("warm", "Waar is het station?"),
        ("short", "Tot morgen."),
    ] {
        let text = engine
            .translate(route, source, &job)
            .map_err(|state| match state {
                State::Failed(reason) => io::Error::other(reason),
                _ => io::Error::other("Translation interrupted"),
            })?;
        println!(
            "CPU nl-en {sample} total_ms={} output={text}",
            start.elapsed().as_millis()
        );
        start = Instant::now();
    }
    if check_offline {
        let pivot = Route {
            source: DUTCH,
            target: GERMAN,
        };
        let text = engine
            .translate(pivot, "Waar is het station?", &job)
            .map_err(|_| io::Error::other("Offline pivot translation failed"))?;
        println!("CPU nl-de output={text}");
        drop(engine);
        let mut dictionary = WordNet::installed()?;
        if !dictionary
            .search("mice")
            .1?
            .iter()
            .any(|entry| entry.lemma == "mouse" && !entry.definition.is_empty())
        {
            return Err(io::Error::other("Offline WordNet lookup failed"));
        }
        println!("WordNet mice -> mouse");
    }
    Ok(())
}

#[cfg(test)]
mod baseline;
