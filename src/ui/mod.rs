mod dictionary;
mod translator;

pub use dictionary::Dictionary;
pub use translator::Translator;

pub(crate) fn repaint_for_worker(context: &egui::Context) {
    // The result is ready before we wake the window. A zero delay would also
    // schedule a second pass in egui 0.38.
    context.request_repaint_after_for(std::time::Duration::from_micros(1), egui::ViewportId::ROOT);
}

#[cfg(test)]
fn measure_typing(word: &str, mut render: impl FnMut(egui::Event)) {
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
