mod dictionary;
mod translator;

pub use dictionary::Dictionary;
pub use translator::Translator;

#[cfg(test)]
fn measure_typing(word: &str, mut render: impl FnMut(eframe::egui::Event)) {
    use eframe::egui;
    use std::time::Instant;
    let mut times = Vec::new();
    for round in 0..50 {
        for ch in word.chars() {
            let start = Instant::now();
            render(egui::Event::Text(ch.to_string()));
            times.push(start.elapsed());
        }
        if round != 49 {
            for _ in word.chars() {
                let start = Instant::now();
                render(egui::Event::Key {
                    key: egui::Key::Backspace,
                    physical_key: None,
                    pressed: true,
                    repeat: false,
                    modifiers: egui::Modifiers::NONE,
                });
                times.push(start.elapsed());
            }
        }
    }
    times.sort_unstable();
    eprintln!(
        "{word} frames={} median={:?} p95={:?}",
        times.len(),
        times[times.len() / 2],
        times[(times.len() * 95).div_ceil(100) - 1]
    );
}
