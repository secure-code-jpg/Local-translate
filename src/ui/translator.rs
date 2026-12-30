use std::sync::Arc;

use crate::languages::{DUTCH, ENGLISH, LANGUAGES, Language};
use crate::translation::{self, Job, State, Worker};

pub struct Translator {
    source_language: Language,
    target_language: Language,
    source_picker: LanguagePicker,
    target_picker: LanguagePicker,
    source_width: Option<f32>,
    output_width: Option<f32>,
    source: String,
    translation: Arc<str>,
    worker: Option<Worker>,
    active: Option<Arc<Job>>,
    status: &'static str,
}

impl Default for Translator {
    fn default() -> Self {
        Self {
            source_language: DUTCH,
            target_language: ENGLISH,
            source_picker: LanguagePicker::default(),
            target_picker: LanguagePicker::default(),
            source_width: None,
            output_width: None,
            source: String::new(),
            translation: Arc::default(),
            worker: None,
            active: None,
            status: "Ready",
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
        let shortcut = ui.input_mut(|input| {
            input.consume_shortcut(&egui::KeyboardShortcut::new(
                egui::Modifiers::CTRL,
                egui::Key::Enter,
            ))
        });
        let previous_pair = (self.source_language, self.target_language);
        let mut swapped = false;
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
        });
        if !swapped && previous_pair != (self.source_language, self.target_language) {
            self.invalidate();
        }

        let translate = ui
            .horizontal(|ui| {
                let clicked = if self.active.is_some() {
                    if ui.button("Stop").on_hover_text("Esc").clicked() {
                        self.stop();
                        ui.ctx().request_repaint();
                    }
                    false
                } else {
                    ui.add_enabled(
                        self.source.len() <= translation::MAX_INPUT
                            && !self.source.trim().is_empty(),
                        egui::Button::new("Translate"),
                    )
                    .on_hover_text("Ctrl+Enter")
                    .clicked()
                };
                ui.label(if self.source.len() > translation::MAX_INPUT {
                    "Source exceeds the 20,000-byte limit."
                } else {
                    self.status
                });
                clicked
            })
            .inner;

        let panel_height = (ui.available_height() - 65.0).max(100.0);
        let mut source_changed = false;
        ui.columns(2, |columns| {
            let source = &mut columns[0];
            let label = source.label("Source text");
            let editor = text_panel(
                source,
                "source-text",
                &mut self.source,
                panel_height,
                &mut self.source_width,
            )
            .labelled_by(label.id);
            if editor.changed() {
                source_changed = true;
                self.invalidate();
            }
            source.horizontal(|ui| {
                if ui
                    .add_enabled(!self.source.is_empty(), egui::Button::new("Clear"))
                    .clicked()
                {
                    self.source.clear();
                    self.invalidate();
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
                &mut self.translation.as_ref(),
                panel_height,
                &mut self.output_width,
            )
            .labelled_by(label.id);
            output.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui
                    .add_enabled(!self.translation.is_empty(), egui::Button::new("Copy"))
                    .clicked()
                {
                    ui.ctx().copy_text(self.translation.to_string());
                }
            });
        });
        if translate || (shortcut && self.active.is_none()) {
            self.start(ui.ctx());
        } else if source_changed
            && self.worker.is_none()
            && self.source.len() <= translation::MAX_INPUT
            && !self.source.trim().is_empty()
        {
            self.ensure_worker(ui.ctx());
            if let Some(worker) = &self.worker {
                worker.prepare(self.source_language, self.target_language);
            }
        }
    }

    fn ensure_worker(&mut self, context: &egui::Context) {
        if self.worker.is_none() {
            match Worker::launch(context.clone()) {
                Ok(worker) => self.worker = Some(worker),
                Err(_) => self.status = "The translation worker could not start.",
            }
        }
    }

    fn start(&mut self, context: &egui::Context) {
        self.ensure_worker(context);
        if let Some(worker) = &self.worker {
            match worker.start(&self.source, self.source_language, self.target_language) {
                Ok(job) => {
                    self.active = Some(job);
                    self.translation = Arc::default();
                    self.status = "Waiting for the translator…";
                    context.request_repaint();
                }
                Err(message) => self.status = message,
            }
        }
    }

    fn poll(&mut self) {
        let Some(update) = self.active.as_ref().and_then(|job| job.take_update()) else {
            return;
        };
        match update {
            State::Loading => self.status = "Loading the translation model…",
            State::Running { partial } => {
                self.status = "Translating · CPU";
                self.translation = partial;
            }
            State::Done { text } => {
                self.translation = text;
                self.status = "Ready · CPU";
                self.active = None;
            }
            State::Failed(message) => {
                self.translation = Arc::default();
                self.status = message;
                self.active = None;
            }
            State::Canceled => {
                self.status = "Translation stopped.";
                self.active = None;
            }
        }
    }

    fn invalidate(&mut self) {
        self.cancel_active();
        self.translation = Arc::default();
        self.status = "Ready";
    }

    fn cancel_active(&mut self) {
        if let Some(job) = self.active.take() {
            job.cancel();
        }
    }

    fn stop(&mut self) {
        self.cancel_active();
        self.status = "Translation stopped.";
    }

    fn swap(&mut self) {
        std::mem::swap(&mut self.source_language, &mut self.target_language);
        // A partial result must never replace the user's source text.
        if self.active.is_some() || self.translation.is_empty() {
            self.invalidate();
        } else {
            // Only the source is editable. Reuse its buffer for the swapped text.
            let output = std::mem::replace(&mut self.translation, Arc::from(self.source.as_str()));
            self.source.clear();
            self.source.push_str(&output);
            self.status = "Ready";
        }
    }
}

impl Drop for Translator {
    fn drop(&mut self) {
        self.cancel_active();
    }
}

fn text_panel(
    ui: &mut egui::Ui,
    id: &str,
    text: &mut dyn egui::TextBuffer,
    height: f32,
    unwrapped_width: &mut Option<f32>,
) -> egui::Response {
    let mut layout = |ui: &egui::Ui, buffer: &dyn egui::TextBuffer, available: f32| {
        let font = egui::TextStyle::Body.resolve(ui.style());
        let visuals = ui.visuals();
        let color = visuals
            .override_text_color
            .unwrap_or_else(|| visuals.widgets.inactive.text_color());
        let spacing = ui.spacing().extra_text_line_spacing;
        ui.fonts_mut(|fonts| {
            let line_height = fonts.row_height(&font) + spacing;
            let mut measure = |width| {
                let mut job = egui::text::LayoutJob::simple(
                    buffer.as_str().to_owned(),
                    font.clone(),
                    color,
                    width,
                );
                job.keep_trailing_whitespace = true;
                job.sections[0].format.line_height = Some(line_height);
                fonts.layout_job(job)
            };
            // Egui keys layouts by width. Use one cache key across resizes when
            // every paragraph fits, and recheck after edits or font changes.
            let fits = unwrapped_width.is_some_and(|width| width < available);
            let mut galley = measure(if fits { f32::INFINITY } else { available });
            *unwrapped_width = Some(galley.intrinsic_size().x);
            if fits && galley.intrinsic_size().x >= available {
                galley = measure(available);
            }
            galley
        })
    };
    let width = ui.available_width();
    egui::ScrollArea::vertical()
        .id_salt(id)
        .max_height(height)
        .show(ui, |ui| {
            ui.add_sized(
                [width, height],
                egui::TextEdit::multiline(text)
                    // One excess character keeps oversized pastes visibly invalid.
                    .char_limit(translation::MAX_INPUT + 1)
                    .desired_width(width)
                    .layouter(&mut layout),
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
                let filter = ui.add(
                    egui::TextEdit::singleline(&mut self.query)
                        .char_limit(64)
                        .hint_text("Find language"),
                );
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
        translator.worker = Some(Worker::with_loader(context.clone(), move |_, _| {
            let _ = loading.recv_timeout(Duration::from_secs(5));
            Err("Test loader finished.")
        })?);
        translator.source.push_str("Een lange zin.");
        translator.start(&context);
        translator.translation = "A long".into();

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
        assert_eq!(translator.translation.as_ref(), "A long");
        assert_eq!(translator.status, "Translation stopped.");
        drop(resume);
        Ok(())
    }

    #[test]
    fn resized_text_matches_default_editor_wrapping_and_style() {
        let context = egui::Context::default();
        let mut cached = None;
        let mut text = "Trein 14:35  \nUtrecht naar Amsterdam\n日本語".to_owned();
        for width in [340.0, 510.0, 80.0, 460.0, 95.0] {
            if width == 95.0 {
                text.push_str(" — next stop, Utrecht.");
            }
            let frame = context.run_ui(Default::default(), |ui| {
                ui.set_width(width);
                text_panel(ui, "test", &mut text, 160.0, &mut cached);
                ui.add_sized(
                    [width, 160.0],
                    egui::TextEdit::multiline(&mut text).desired_width(width),
                );
            });
            let galleys: Vec<_> = frame
                .shapes
                .iter()
                .filter_map(|shape| {
                    if let egui::Shape::Text(label) = &shape.shape
                        && label.galley.text() == text
                    {
                        Some(&label.galley)
                    } else {
                        None
                    }
                })
                .collect();
            assert_eq!(galleys.len(), 2);
            assert_eq!(galleys[0].rows, galleys[1].rows);
            assert_eq!(galleys[0].job.sections, galleys[1].job.sections);
            frame.drop_without_applying_deltas();
        }
    }

    pub(super) fn render(
        translator: &mut Translator,
        context: &egui::Context,
        width: f32,
        events: Vec<egui::Event>,
    ) -> egui::Pos2 {
        let frame = context.run_ui(
            egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(width, 620.0),
                )),
                events,
                ..Default::default()
            },
            |ui| translator.show(ui),
        );
        let swap = frame
            .shapes
            .iter()
            .find_map(|clipped| match &clipped.shape {
                egui::Shape::Text(text) if text.galley.text() == "⇄ Swap" => {
                    Some(text.galley.rect.translate(text.pos.to_vec2()).center())
                }
                _ => None,
            });
        frame.drop_without_applying_deltas();
        swap.expect("Swap should be visible")
    }

    pub(super) fn click(translator: &mut Translator, context: &egui::Context, pos: egui::Pos2) {
        for pressed in [true, false] {
            let event = egui::Event::PointerButton {
                pos,
                button: egui::PointerButton::Primary,
                pressed,
                modifiers: egui::Modifiers::NONE,
            };
            render(
                translator,
                context,
                920.0,
                vec![egui::Event::PointerMoved(pos), event],
            );
        }
    }

    #[test]
    fn oversized_paste_stays_invalid_and_does_not_start_the_worker() {
        let context = egui::Context::default();
        let mut translator = Translator::default();
        render(&mut translator, &context, 920.0, vec![]);
        click(&mut translator, &context, egui::pos2(100.0, 150.0));
        render(
            &mut translator,
            &context,
            920.0,
            vec![egui::Event::Paste("a".repeat(50_000))],
        );
        assert_eq!(translator.source.len(), translation::MAX_INPUT + 1);
        assert!(translator.worker.is_none());
    }

    #[test]
    fn editing_or_swapping_supersedes_work_without_losing_source() -> io::Result<()> {
        let context = egui::Context::default();
        let (resume, loading) = mpsc::sync_channel::<()>(1);
        let mut translator = Translator::default();
        translator.worker = Some(Worker::with_loader(context.clone(), move |_, _| {
            let _ = loading.recv_timeout(Duration::from_secs(5));
            Err("Test loader finished.")
        })?);
        translator.source = "Een lange zin.".into();
        translator.start(&context);
        translator.translation = "A long".into();
        let swap = render(&mut translator, &context, 920.0, vec![]);
        click(&mut translator, &context, swap);
        assert!(translator.active.is_none());
        assert_eq!(translator.source_language, ENGLISH);
        assert_eq!(translator.source, "Een lange zin.");
        assert!(translator.translation.is_empty());

        translator.start(&context);
        translator.translation = "Another partial".into();
        click(&mut translator, &context, egui::pos2(100.0, 150.0));
        render(
            &mut translator,
            &context,
            920.0,
            vec![egui::Event::Text("!".into())],
        );
        assert!(translator.source.contains('!'));
        assert!(translator.active.is_none());
        assert!(translator.translation.is_empty());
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

        translator.translation = "Te bewaren tekst".into();
        let cached = Arc::clone(&translator.translation);
        translator.swap();
        assert_eq!(translator.source, "Te bewaren tekst");
        assert_eq!(translator.translation.as_ref(), "Text to retain");
        translator.source.clear();
        assert_eq!(cached.as_ref(), "Te bewaren tekst");
    }
}

#[cfg(test)]
mod benchmark;
