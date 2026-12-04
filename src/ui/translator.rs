use std::sync::Arc;

use eframe::egui;

use crate::languages::{DUTCH, ENGLISH, LANGUAGES, Language};
use crate::translation::{self, Job, State, Worker};

pub struct Translator {
    source_language: Language,
    target_language: Language,
    source_picker: LanguagePicker,
    target_picker: LanguagePicker,
    source: String,
    translation: String,
    worker: Option<Worker>,
    active: Option<Arc<Job>>,
    status: String,
}

impl Default for Translator {
    fn default() -> Self {
        Self {
            source_language: DUTCH,
            target_language: ENGLISH,
            source_picker: LanguagePicker::default(),
            target_picker: LanguagePicker::default(),
            source: String::new(),
            translation: String::new(),
            worker: None,
            active: None,
            status: String::new(),
        }
    }
}

impl Translator {
    pub fn show(&mut self, ui: &mut egui::Ui) {
        self.poll();
        if self.active.is_some()
            && ui.input_mut(|input| input.consume_key(egui::Modifiers::NONE, egui::Key::Escape))
        {
            self.stop();
        }
        let busy = self.active.is_some();
        let shortcut = !busy
            && ui.input_mut(|input| {
                input.consume_shortcut(&egui::KeyboardShortcut::new(
                    egui::Modifiers::CTRL,
                    egui::Key::Enter,
                ))
            });
        let previous_pair = (self.source_language, self.target_language);
        let mut swapped = false;
        ui.add_enabled_ui(!busy, |ui| {
            ui.horizontal(|ui| {
                let picker_width = (ui.available_width() - 92.0) / 2.0;
                ui.vertical(|ui| {
                    self.source_picker.show(
                        ui,
                        "Source language",
                        &mut self.source_language,
                        self.target_language,
                        picker_width,
                    );
                });
                ui.vertical(|ui| {
                    ui.add_space(
                        ui.text_style_height(&egui::TextStyle::Body) + ui.spacing().item_spacing.y,
                    );
                    if ui.button("⇄ Swap").clicked() {
                        self.swap();
                        swapped = true;
                    }
                });
                ui.vertical(|ui| {
                    self.target_picker.show(
                        ui,
                        "Target language",
                        &mut self.target_language,
                        self.source_language,
                        picker_width,
                    );
                });
            })
        });
        if previous_pair != (self.source_language, self.target_language) {
            if !swapped {
                self.translation.clear();
            }
            self.status.clear();
        }

        let translate = ui
            .horizontal(|ui| {
                let clicked = if busy {
                    if ui.button("Stop").on_hover_text("Esc").clicked() {
                        self.stop();
                        ui.ctx().request_repaint();
                    }
                    false
                } else {
                    ui.add_enabled(
                        !self.source.trim().is_empty()
                            && self.source.len() <= translation::MAX_INPUT,
                        egui::Button::new("Translate"),
                    )
                    .on_hover_text("Ctrl+Enter")
                    .clicked()
                };
                ui.label(if self.source.len() > translation::MAX_INPUT {
                    "Source exceeds the 20,000-byte limit."
                } else if self.status.is_empty() {
                    "Ready"
                } else {
                    &self.status
                });
                clicked
            })
            .inner;

        let busy = self.active.is_some();
        let panel_height = (ui.available_height() - 65.0).max(100.0);
        let mut source_changed = false;
        ui.columns(2, |columns| {
            let source = &mut columns[0];
            let label = source.label("Source text");
            let editor = if busy {
                let mut read_only = self.source.as_str();
                text_panel(source, "source-text", &mut read_only, panel_height)
            } else {
                text_panel(source, "source-text", &mut self.source, panel_height)
            }
            .labelled_by(label.id);
            if editor.changed() {
                source_changed = true;
                self.translation.clear();
                self.status.clear();
            }
            source.horizontal(|ui| {
                if ui
                    .add_enabled(!busy && !self.source.is_empty(), egui::Button::new("Clear"))
                    .clicked()
                {
                    self.status.clear();
                    self.source.clear();
                    self.translation.clear();
                    editor.request_focus();
                }
                if ui.add_enabled(!busy, egui::Button::new("Paste")).clicked() {
                    editor.request_focus();
                    ui.ctx()
                        .send_viewport_cmd(egui::ViewportCommand::RequestPaste);
                }
            });

            let output = &mut columns[1];
            let label = output.label("Translated text");
            text_panel(
                output,
                "translated-text",
                &mut self.translation.as_str(),
                panel_height,
            )
            .labelled_by(label.id);
            output.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui
                    .add_enabled(!self.translation.is_empty(), egui::Button::new("Copy"))
                    .clicked()
                {
                    ui.ctx().copy_text(self.translation.clone());
                }
            });
        });
        if translate || shortcut {
            self.start(ui.ctx());
        } else if source_changed
            && self.worker.is_none()
            && self.source.len() <= translation::MAX_INPUT
            && !self.source.trim().is_empty()
        {
            self.ensure_worker(ui.ctx());
            if let Some(worker) = &self.worker {
                worker.prepare();
            }
        }
    }

    fn ensure_worker(&mut self, context: &egui::Context) {
        if self.worker.is_none() {
            match Worker::launch(context.clone()) {
                Ok(worker) => self.worker = Some(worker),
                Err(_) => self.status = "The translation worker could not start.".into(),
            }
        }
    }

    fn start(&mut self, context: &egui::Context) {
        self.ensure_worker(context);
        if let Some(worker) = &self.worker {
            match worker.start(&self.source, self.source_language, self.target_language) {
                Ok(job) => {
                    self.active = Some(job);
                    self.translation.clear();
                    self.status = "Waiting for the translator…".into();
                    context.request_repaint();
                }
                Err(message) => self.status = message.into(),
            }
        }
    }

    fn poll(&mut self) {
        let Some(update) = self.active.as_ref().and_then(|job| job.take_update()) else {
            return;
        };
        match update {
            State::Loading => self.status = "Loading the translation model…".into(),
            State::Running { device, partial } => {
                self.status = format!("Translating · {}", device.label());
                self.translation = partial;
            }
            State::Done { device, text } => {
                self.translation = text;
                self.status = format!("Ready · {}", device.label());
                self.active = None;
            }
            State::Failed(message) => {
                self.translation.clear();
                self.status = message.into();
                self.active = None;
            }
            State::Canceled => {
                self.status = "Translation stopped.".into();
                self.active = None;
            }
        }
    }

    fn stop(&mut self) {
        if let Some(job) = self.active.take() {
            job.cancel();
            self.status = "Translation stopped.".into();
        }
    }

    fn swap(&mut self) {
        std::mem::swap(&mut self.source_language, &mut self.target_language);
        if !self.translation.is_empty() {
            std::mem::swap(&mut self.source, &mut self.translation);
        }
    }
}

impl Drop for Translator {
    fn drop(&mut self) {
        if let Some(job) = &self.active {
            job.cancel();
        }
    }
}

fn text_panel(
    ui: &mut egui::Ui,
    id: &str,
    text: &mut dyn egui::TextBuffer,
    height: f32,
) -> egui::Response {
    let width = ui.available_width();
    egui::ScrollArea::vertical()
        .id_salt(id)
        .max_height(height)
        .show(ui, |ui| {
            ui.add_sized(
                [width, height],
                egui::TextEdit::multiline(text).desired_width(width),
            )
        })
        .inner
}

#[derive(Default)]
struct LanguagePicker {
    query: String,
    open: bool,
}

impl LanguagePicker {
    fn show(
        &mut self,
        ui: &mut egui::Ui,
        label: &str,
        language: &mut Language,
        excluded: Language,
        width: f32,
    ) {
        let label = ui.label(label);
        let popup = egui::ComboBox::from_id_salt(label.id)
            .selected_text(language.name)
            .width(width)
            .height(250.0)
            .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
            .show_ui(ui, |ui| {
                if !self.open {
                    self.query.clear();
                }
                let filter =
                    ui.add(egui::TextEdit::singleline(&mut self.query).hint_text("Find language"));
                if !self.open {
                    filter.request_focus();
                }
                let query = self.query.trim();
                let mut found = false;
                for option in LANGUAGES {
                    if option == excluded || !option.matches(query) {
                        continue;
                    }
                    found = true;
                    if ui.selectable_value(language, option, option.name).clicked() {
                        ui.close();
                    }
                }
                if !found {
                    ui.label("No matching languages");
                }
            });
        self.open = popup.inner.is_some();
        popup.response.labelled_by(label.id);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{io, sync::mpsc, time::Duration};

    #[test]
    fn translator_fits_the_minimum_window() {
        let context = egui::Context::default();
        let bounds = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(540.0, 360.0));
        let mut translator = Translator::default();
        translator.source = "Text to translate. ".repeat(100);
        let frame = context.run_ui(
            egui::RawInput {
                screen_rect: Some(bounds),
                ..Default::default()
            },
            |ui| {
                translator.show(ui);
                assert!(ui.min_rect().max.x <= bounds.max.x);
            },
        );
        assert!(button_in_bounds(&frame.shapes, "Translate", bounds));
        frame.drop_without_applying_deltas();
    }

    #[test]
    fn escape_stops_and_keeps_partial_text() -> io::Result<()> {
        let context = egui::Context::default();
        let bounds = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(540.0, 360.0));
        let (resume, loading) = mpsc::channel::<()>();
        let mut translator = Translator::default();
        translator.worker = Some(Worker::with_loader(context.clone(), move || {
            let _ = loading.recv_timeout(Duration::from_secs(5));
            Err("Test loader finished.")
        })?);
        translator.source.push_str("Een lange zin.");
        translator.start(&context);
        translator.translation.push_str("A long");

        let frame = context.run_ui(
            egui::RawInput {
                screen_rect: Some(bounds),
                ..Default::default()
            },
            |ui| translator.show(ui),
        );
        assert!(button_in_bounds(&frame.shapes, "Stop", bounds));
        frame.drop_without_applying_deltas();

        let frame = context.run_ui(
            egui::RawInput {
                screen_rect: Some(bounds),
                events: vec![egui::Event::Key {
                    key: egui::Key::Escape,
                    physical_key: None,
                    pressed: true,
                    repeat: false,
                    modifiers: egui::Modifiers::NONE,
                }],
                ..Default::default()
            },
            |ui| translator.show(ui),
        );
        assert!(button_in_bounds(&frame.shapes, "Translate", bounds));
        frame.drop_without_applying_deltas();
        assert!(translator.active.is_none());
        assert_eq!(translator.source, "Een lange zin.");
        assert_eq!(translator.translation, "A long");
        assert_eq!(translator.status, "Translation stopped.");
        drop(resume);
        Ok(())
    }

    fn button_in_bounds(
        shapes: &[egui::epaint::ClippedShape],
        label: &str,
        bounds: egui::Rect,
    ) -> bool {
        shapes.iter().any(|clipped| {
            let egui::Shape::Text(text) = &clipped.shape else {
                return false;
            };
            let rect = text.galley.rect.translate(text.pos.to_vec2());
            text.galley.text() == label
                && bounds.contains_rect(rect)
                && clipped.clip_rect.contains_rect(rect)
        })
    }

    #[test]
    fn swap_keeps_untranslated_text_in_the_editor() {
        let mut translator = Translator::default();
        translator.source.push_str("Text to retain");
        translator.swap();
        assert_eq!(translator.source_language, ENGLISH);
        assert_eq!(translator.target_language, DUTCH);
        assert_eq!(translator.source, "Text to retain");
        assert!(translator.translation.is_empty());
    }
}
