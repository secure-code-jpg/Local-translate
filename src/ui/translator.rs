use eframe::egui;

use crate::languages::{ENGLISH, GERMAN, LANGUAGES, Language};

pub struct Translator {
    source_language: Language,
    target_language: Language,
    source_picker: LanguagePicker,
    target_picker: LanguagePicker,
    source: String,
    translation: String,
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
        }
    }
}

impl Translator {
    pub fn show(&mut self, ui: &mut egui::Ui) {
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
        });

        let panel_height = (ui.available_height() - 120.0).max(100.0);
        ui.columns(2, |columns| {
            let source = &mut columns[0];
            let label = source.label("Source text");
            let editor = text_panel(source, "source-text", &mut self.source, panel_height)
                .labelled_by(label.id);
            source.horizontal(|ui| {
                if ui
                    .add_enabled(!self.source.is_empty(), egui::Button::new("Clear"))
                    .clicked()
                {
                    self.source.clear();
                    self.translation.clear();
                    editor.request_focus();
                }
                if ui.button("Paste").clicked() {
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

        ui.horizontal(|ui| {
            ui.label("Translation engine unavailable.");
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.add_enabled(false, egui::Button::new("Translate"));
            });
        });
    }

    fn swap(&mut self) {
        std::mem::swap(&mut self.source_language, &mut self.target_language);
        if !self.translation.is_empty() {
            std::mem::swap(&mut self.source, &mut self.translation);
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
        let painted = !frame.shapes.is_empty();
        frame.drop_without_applying_deltas();
        assert!(painted);
    }

    #[test]
    fn swap_keeps_untranslated_text_in_the_editor() {
        let mut translator = Translator {
            source: "Text to retain".into(),
            ..Translator::default()
        };
        translator.swap();
        assert_eq!(translator.source_language, GERMAN);
        assert_eq!(translator.target_language, ENGLISH);
        assert_eq!(translator.source, "Text to retain");
        assert!(translator.translation.is_empty());
    }
}
