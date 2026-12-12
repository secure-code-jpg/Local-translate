//! Headless release measurements driven by tools/baseline.py.

use std::io;
use std::thread;
use std::time::{Duration, Instant};

use crate::dictionary::WordNet;
use crate::languages::{DUTCH, ENGLISH, GERMAN, Language};
use crate::translation::{MAX_INPUT, State, Worker};

fn record(name: &str, start: Instant, words: usize) {
    println!("sample {name} {} {words}", start.elapsed().as_nanos());
}

fn passage(lines: usize, first: usize) -> String {
    use std::fmt::Write;

    let mut text = String::new();
    for number in first..first + lines {
        writeln!(
            text,
            "De trein naar Utrecht vertrekt nu van spoor {number:04}."
        )
        .unwrap();
    }
    assert_eq!(text.len(), lines * 50);
    text
}

fn request(worker: &Worker, target: Language, name: &str, source: &str) -> io::Result<String> {
    let words = source.split_whitespace().count();
    let start = Instant::now();
    let job = worker
        .start(source, DUTCH, target)
        .map_err(io::Error::other)?;
    let mut canceled = None;
    while start.elapsed() < Duration::from_secs(180) {
        match job.take_update() {
            Some(State::Done { text }) => {
                record(name, start, words);
                assert_ne!(name, "cancel");
                assert!(!text.is_empty());
                return Ok(text);
            }
            Some(State::Running { partial })
                if name == "cancel" && !partial.is_empty() && canceled.is_none() =>
            {
                canceled = Some(Instant::now());
                job.cancel();
            }
            Some(State::Canceled) => {
                record(
                    name,
                    canceled.ok_or_else(|| io::Error::other("unexpected cancellation"))?,
                    0,
                );
                return Ok(String::new());
            }
            Some(State::Failed(reason)) => return Err(io::Error::other(reason)),
            _ => {}
        }
        // Avoid busy polling during inference while resolving short cache hits.
        thread::sleep(if name == "repeat" || canceled.is_some() {
            Duration::from_micros(100)
        } else {
            Duration::from_millis(1)
        });
    }
    job.cancel();
    Err(io::Error::new(io::ErrorKind::TimedOut, name.to_owned()))
}

fn translation(target: Language) -> io::Result<()> {
    let worker = Worker::launch(Default::default())?;
    request(
        &worker,
        target,
        "first",
        "De volgende trein vertrekt om 14:35.",
    )?;
    if std::env::var_os("BASELINE_FIRST_ONLY").is_some() {
        thread::sleep(Duration::from_millis(100));
        return Ok(());
    }

    println!("phase idle");
    thread::sleep(Duration::from_secs(3));
    println!("phase active");
    request(&worker, target, "short", "Waar is het station?")?;
    request(&worker, target, "medium", &passage(10, 1000))?;
    request(&worker, target, "long", &passage(100, 2000))?;
    let mut full = passage(400, 3000);
    assert_eq!(full.len(), MAX_INPUT);
    let output = request(&worker, target, "max", &full)?;
    assert_eq!(output, request(&worker, target, "repeat", &full)?);
    let offset = full.find("3200").unwrap();
    full.replace_range(offset..offset + 4, "8900");
    request(&worker, target, "edited", &full)?;
    let other = if target == ENGLISH { GERMAN } else { ENGLISH };
    request(
        &worker,
        other,
        "switch",
        "De volgende trein vertrekt om 14:35.",
    )?;
    request(&worker, other, "cancel", &passage(400, 5000))?;
    Ok(())
}

#[test]
#[ignore = "requires Firefox models"]
fn direct() -> io::Result<()> {
    translation(ENGLISH)
}

#[test]
#[ignore = "requires Firefox models"]
fn pivot() -> io::Result<()> {
    translation(GERMAN)
}

#[test]
#[ignore = "requires WordNet"]
fn dictionary() -> io::Result<()> {
    let start = Instant::now();
    let mut dictionary = WordNet::installed()?;
    record("open", start, 0);
    for name in ["first", "repeat", "inflected", "missing"] {
        let query = match name {
            "inflected" => "children",
            "missing" => "zzzxxyyqq",
            _ => "train",
        };
        let start = Instant::now();
        let meanings = dictionary.lookup(query)?;
        record(name, start, 0);
        assert_eq!(meanings.is_empty(), name == "missing");
    }
    // Leave the loaded index resident for the external sampler.
    thread::sleep(Duration::from_millis(100));
    Ok(())
}

#[test]
#[ignore = "headless startup measurement"]
fn layout() {
    use eframe::egui;

    let start = Instant::now();
    let context = egui::Context::default();
    let mut translator = crate::ui::Translator::default();
    let bounds = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(920.0, 620.0));
    for name in ["first", "repeat"] {
        let frame_start = Instant::now();
        let frame = context.run_ui(
            egui::RawInput {
                screen_rect: Some(bounds),
                ..Default::default()
            },
            |ui| translator.show(ui),
        );
        record(name, if name == "first" { start } else { frame_start }, 0);
        assert!(!frame.shapes.is_empty());
        frame.drop_without_applying_deltas();
    }
    thread::sleep(Duration::from_millis(100));
}

#[test]
#[ignore = "long-running memory stress test, run separately with tools/memory.py"]
fn memory_stress() -> io::Result<()> {
    use crate::ui::{Dictionary, Translator};
    use eframe::egui;

    let context = egui::Context::default();
    let mut dictionary = Dictionary::default();
    let mut translator = Translator::default();
    let worker = Worker::launch(context.clone())?;
    let checkpoint = |phase: &str| {
        println!("memory {phase}");
        thread::sleep(Duration::from_millis(180));
    };
    checkpoint("empty");
    for number in 1..=100 {
        request(
            &worker,
            ENGLISH,
            "sentence",
            &format!("Dit is trein {number}."),
        )?;
        if number % 20 == 0 {
            checkpoint("sentences");
        }
    }

    for number in 1..=50 {
        let target = if number % 2 == 1 { GERMAN } else { ENGLISH };
        request(
            &worker,
            target,
            "change",
            &format!("Dit is spoor {number}."),
        )?;
        if number % 10 == 0 {
            checkpoint("switches");
        }
    }

    for number in 1..=50 {
        for show_dictionary in [true, false] {
            let frame = context.run_ui(egui::RawInput::default(), |ui| {
                if show_dictionary {
                    dictionary.show(ui);
                } else {
                    translator.show(ui);
                }
            });
            frame.drop_without_applying_deltas();
            thread::sleep(Duration::from_millis(10));
        }
        if number % 10 == 0 {
            checkpoint("tabs");
        }
    }
    assert!(dictionary.is_ready());
    for first in [1000, 2000, 3000] {
        let full = passage(400, first);
        assert_eq!(full.len(), MAX_INPUT);
        request(&worker, ENGLISH, "maximum", &full)?;
        checkpoint("maximum");
    }

    for number in 1..=50 {
        // A short first segment gives a progress update during the next long segment.
        let text = format!(
            "Trein {number} vertrekt.{}{}",
            "\n".repeat(2048),
            passage(100, 5000)
        );
        request(&worker, ENGLISH, "cancel", &text)?;
        if number % 10 == 0 {
            checkpoint("canceled");
        }
    }

    let source = "De volgende trein vertrekt om 14:35.";
    let original = request(&worker, GERMAN, "recover", source)?;
    checkpoint("recovered");
    thread::sleep(Duration::from_secs(63));
    checkpoint("idle");
    assert_eq!(request(&worker, GERMAN, "repeat", source)?, original);
    checkpoint("cached");
    request(&worker, ENGLISH, "restart", "Waar is het station?")?;
    checkpoint("restarted");
    drop(worker);
    checkpoint("shutdown");
    Ok(())
}
