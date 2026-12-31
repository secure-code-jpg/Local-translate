use crate::ui::{Dictionary, Translator};

#[derive(Clone, Copy, Default, PartialEq, Eq)]
enum Mode {
    #[default]
    Translator,
    Dictionary,
}

#[derive(Default)]
pub struct LocalTranslate {
    mode: Mode,
    last_input: f64,
    pub(crate) translator: Translator,
    dictionary: Dictionary,
}

impl LocalTranslate {
    pub(crate) fn show(&mut self, ui: &mut egui::Ui) {
        let (now, has_input) = ui.input(|input| (input.time, !input.events.is_empty()));
        if has_input {
            self.last_input = now;
            ui.input_mut(|input| {
                if input.consume_key(egui::Modifiers::CTRL, egui::Key::Num1) {
                    self.mode = Mode::Translator;
                }
                if input.consume_key(egui::Modifiers::CTRL, egui::Key::Num2) {
                    self.mode = Mode::Dictionary;
                }
            });
        }
        // Keep the caret visible without scheduling blink frames indefinitely.
        if now - self.last_input >= 5.0 {
            ui.visuals_mut().text_cursor.blink = false;
        }
        // The software painter already clears the whole window to panel_fill.
        egui::Frame::NONE.inner_margin(8).show(ui, |ui| {
            ui.set_min_size(ui.available_size());
            ui.spacing_mut().item_spacing.y = 10.0;

            ui.horizontal(|ui| {
                ui.selectable_value(&mut self.mode, Mode::Translator, "Translator")
                    .on_hover_text("Ctrl+1");
                ui.selectable_value(&mut self.mode, Mode::Dictionary, "Dictionary")
                    .on_hover_text("Ctrl+2");
                if self.mode == Mode::Translator {
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        self.translator.controls(ui);
                    });
                }
            });
            ui.separator();

            match self.mode {
                Mode::Translator => self.translator.show(ui),
                Mode::Dictionary => self.dictionary.show(ui),
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn idle_caret_stops_requesting_frames_and_resumes_on_input() {
        let context = egui::Context::default();
        let mut app = LocalTranslate::default();
        let mut run = |time, events| {
            let frame = context.run_ui(
                egui::RawInput {
                    time: Some(time),
                    focused: true,
                    events,
                    ..Default::default()
                },
                |ui| app.show(ui),
            );
            let delay = frame.viewport_output[&egui::ViewportId::ROOT].repaint_delay;
            frame.drop_without_applying_deltas();
            delay
        };
        let pos = egui::pos2(80.0, 190.0);
        let click = |pressed| egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        };
        run(0.0, vec![]);
        run(0.1, vec![egui::Event::PointerMoved(pos), click(true)]);
        run(0.2, vec![click(false)]);
        run(0.5, vec![]);
        let forever = std::time::Duration::MAX;
        assert!(run(1.0, vec![]) < forever);
        assert_eq!(run(6.0, vec![]), forever);
        run(7.0, vec![click(true)]);
        run(7.1, vec![click(false)]);
        run(7.2, vec![]);
        assert!(run(8.0, vec![]) < forever);
        assert_eq!(run(13.0, vec![]), forever);
    }
}
