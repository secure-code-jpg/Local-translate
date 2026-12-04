use std::sync::Arc;

use eframe::egui;

use crate::languages::{ENGLISH, GERMAN, LANGUAGES, Language};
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
            source_language: ENGLISH,
            target_language: GERMAN,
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
                let clicked = if let Some(job) = &self.active {
                    if ui
                        .add_enabled(!job.is_canceled(), egui::Button::new("Cancel"))
                        .clicked()
                    {
                        job.cancel();
                        self.status = "Canceling…".into();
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
                    "Source exceeds the 2,048-byte limit."
                } else if self.status.is_empty() {
                    "Ready"
                } else {
                    &self.status
                });
                clicked
            })
            .inner;

        let panel_height = (ui.available_height() - 65.0).max(100.0);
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
        }
    }

    fn start(&mut self, context: &egui::Context) {
        if self.worker.is_none() {
            match Worker::launch(context.clone()) {
                Ok(worker) => self.worker = Some(worker),
                Err(_) => {
                    self.status = "The translation worker could not start.".into();
                    return;
                }
            }
        }
        if let Some(worker) = &self.worker {
            match worker.start(&self.source, self.source_language, self.target_language) {
                Ok(job) => {
                    self.active = Some(job);
                    self.translation.clear();
                    self.status = "Loading the translation model…".into();
                }
                Err(message) => self.status = message.into(),
            }
        }
    }

    fn poll(&mut self) {
        let Some(job) = self.active.as_ref() else {
            return;
        };
        match job.snapshot() {
            State::Loading => {}
            State::Running { device, partial } => {
                if !job.is_canceled() {
                    self.status = format!("Translating · {}", device.label());
                    self.translation = partial;
                }
            }
            State::Done { device, text } if !job.is_canceled() => {
                self.translation = text;
                self.status = format!("Ready · {}", device.label());
                self.active = None;
            }
            State::Failed(message) => {
                self.translation.clear();
                self.status = message.into();
                self.active = None;
            }
            State::Canceled | State::Done { .. } => {
                self.translation.clear();
                self.status = "Translation canceled.".into();
                self.active = None;
            }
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
        let button_is_visible = frame.shapes.iter().any(|clipped| {
            let egui::Shape::Text(text) = &clipped.shape else {
                return false;
            };
            let rect = text.galley.rect.translate(text.pos.to_vec2());
            text.galley.text() == "Translate"
                && bounds.contains_rect(rect)
                && clipped.clip_rect.contains_rect(rect)
        });
        frame.drop_without_applying_deltas();
        assert!(button_is_visible, "the Translate button must be visible");
    }

    #[test]
    fn swap_keeps_untranslated_text_in_the_editor() {
        let mut translator = Translator::default();
        translator.source.push_str("Text to retain");
        translator.swap();
        assert_eq!(translator.source_language, GERMAN);
        assert_eq!(translator.target_language, ENGLISH);
        assert_eq!(translator.source, "Text to retain");
        assert!(translator.translation.is_empty());
    }
}
