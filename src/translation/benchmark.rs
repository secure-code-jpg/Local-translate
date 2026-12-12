use std::io;
use std::time::Instant;

use super::{Engine, Job, State};
use crate::languages::{DUTCH, ENGLISH};

pub fn run() -> io::Result<()> {
    let job = Job {
        canceled: false.into(),
        update: None.into(),
        repaint: Default::default(),
    };
    let mut start = Instant::now();
    let mut engine = Engine::start(DUTCH, ENGLISH)?;
    for (sample, source) in [
        ("cold", "De volgende trein vertrekt om 14:35."),
        ("warm", "Waar is het station?"),
        ("short", "Tot morgen."),
    ] {
        let text = engine
            .translate(source, &job)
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
    Ok(())
}

#[cfg(test)]
mod baseline;
