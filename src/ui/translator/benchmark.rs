//! Release measurements of egui input processing during real inference.

use super::tests::{click, render};
use super::*;

#[test]
#[ignore = "requires prepared Firefox models"]
fn responsiveness() {
    use std::fmt::Write;
    use std::time::{Duration, Instant};

    let context = egui::Context::default();
    let mut translator = Translator::default();
    for number in 1000..1400 {
        writeln!(
            translator.source,
            "De trein naar Utrecht vertrekt nu van spoor {number:04}."
        )
        .unwrap();
    }
    assert_eq!(translator.source.len(), translation::MAX_INPUT);
    translator.start(&context);
    let mut resize = Vec::with_capacity(60);
    let deadline = Instant::now() + Duration::from_secs(90);
    for step in 0..60 {
        assert!(Instant::now() < deadline);
        let width = 540.0 + step as f32 * 6.0;
        let start = Instant::now();
        render(&mut translator, &context, width, vec![]);
        resize.push(start.elapsed());
        assert!(translator.active.is_some(), "{}", translator.status);
        std::thread::sleep(Duration::from_millis(16));
    }
    while translator.translation.is_empty() {
        assert!(Instant::now() < deadline && translator.active.is_some());
        render(&mut translator, &context, 920.0, vec![]);
        std::thread::sleep(Duration::from_millis(16));
    }
    render(&mut translator, &context, 920.0, vec![]);
    click(&mut translator, &context, egui::pos2(100.0, 150.0));
    assert!(translator.active.is_some());
    let start = Instant::now();
    let swap = render(
        &mut translator,
        &context,
        920.0,
        vec![egui::Event::Text("!".into())],
    );
    eprintln!("edit {:?}", start.elapsed());
    assert!(translator.source.contains('!'));
    assert!(translator.active.is_none());
    assert!(translator.translation.is_empty());
    translator.source.retain(|character| character != '!');
    assert_eq!(translator.source.len(), translation::MAX_INPUT);
    let mut switches = Vec::with_capacity(50);
    for number in 1..=50 {
        if number % 2 == 1 {
            translator.start(&context);
            assert!(translator.active.is_some());
        }
        let start = Instant::now();
        click(&mut translator, &context, swap);
        switches.push(start.elapsed());
        assert!(translator.active.is_none());
        assert_eq!(
            translator.source_language,
            Some(if number % 2 == 1 { ENGLISH } else { DUTCH })
        );
        assert!(translator.translation.is_empty());
    }
    for (case, mut samples) in [("resize", resize), ("swap", switches)] {
        samples.sort();
        eprintln!(
            "{case} n={} median={:?} p95={:?} max={:?}",
            samples.len(),
            samples[samples.len() / 2],
            samples[(samples.len() * 95).div_ceil(100) - 1],
            samples[samples.len() - 1]
        );
    }
    translator.source = "Waar is het station?".into();
    translator.start(&context);
    while translator.active.is_some() {
        assert!(Instant::now() < deadline);
        render(&mut translator, &context, 920.0, vec![]);
        std::thread::sleep(Duration::from_millis(16));
    }
    assert!(
        translator.translation.to_lowercase().contains("station"),
        "{}",
        translator.status
    );
}

#[test]
#[ignore = "headless input measurement"]
fn rapid_language_input() {
    let context = egui::Context::default();
    let mut translator = Translator::default();
    render(&mut translator, &context, 920.0, vec![]);
    click(&mut translator, &context, egui::pos2(60.0, 28.0));
    render(&mut translator, &context, 920.0, vec![]);
    assert!(translator.source_picker.open);
    crate::ui::measure_typing("German", |event| {
        render(&mut translator, &context, 920.0, vec![event]);
    });
    assert_eq!(translator.source_picker.query, "German");
    render(
        &mut translator,
        &context,
        920.0,
        vec![egui::Event::Paste("a".repeat(50_000))],
    );
    assert_eq!(translator.source_picker.query.len(), 64);
}
