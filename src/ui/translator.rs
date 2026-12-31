mod files;
mod panel;

use std::sync::Arc;

use egui::{Key, Modifiers};
use unicode_segmentation::UnicodeSegmentation;
use winit::window::Window;

use crate::languages::{self, DUTCH, ENGLISH, LANGUAGES, Language};
use crate::translation::{self, Job, State, Worker};
use files::{Action, Dialog, Outcome};
use panel::Panel;

pub struct Translator {
    // None means detect on request. Only concrete languages reach the worker.
    source_language: Option<Language>,
    detected: Option<Language>,
    target_language: Language,
    source_picker: LanguagePicker,
    target_picker: LanguagePicker,
    source_panel: Panel,
    output_panel: Panel,
    sync_scroll: bool,
    font_delta: f32,
    source: String,
    summary: Option<String>,
    translation: Arc<str>,
    complete: bool,
    paste_and_translate: bool,
    dialog: Dialog,
    worker: Option<Worker>,
    active: Option<Arc<Job>>,
    status: &'static str,
}

impl Default for Translator {
    fn default() -> Self {
        Self {
            source_language: Some(DUTCH),
            detected: None,
            target_language: ENGLISH,
            source_picker: LanguagePicker::default(),
            target_picker: LanguagePicker::default(),
            source_panel: Panel::default(),
            output_panel: Panel::default(),
            sync_scroll: true,
            font_delta: 0.0,
            source: String::new(),
            summary: None,
            translation: Arc::default(),
            complete: false,
            paste_and_translate: false,
            dialog: Dialog::Idle,
            worker: None,
            active: None,
            status: "Ready",
        }
    }
}

impl Translator {
    pub fn controls(&mut self, ui: &mut egui::Ui) {
        let (larger, smaller, reset) = ui.input_mut(|input| {
            (
                input.consume_key(Modifiers::CTRL, Key::Plus)
                    || input.consume_key(Modifiers::CTRL, Key::Equals),
                input.consume_key(Modifiers::CTRL, Key::Minus),
                input.consume_key(Modifiers::CTRL, Key::Num0),
            )
        });
        if ui
            .button("A+")
            .on_hover_text("Larger text (Ctrl +)")
            .clicked()
            || larger
        {
            self.font_delta = (self.font_delta + 2.0).min(22.0);
        }
        if ui
            .button("A")
            .on_hover_text("Reset text size (Ctrl+0)")
            .clicked()
            || reset
        {
            self.font_delta = 0.0;
        }
        if ui
            .button("A−")
            .on_hover_text("Smaller text (Ctrl −)")
            .clicked()
            || smaller
        {
            self.font_delta = (self.font_delta - 2.0).max(-4.0);
        }
        if ui.checkbox(&mut self.sync_scroll, "Sync scroll").changed() {
            self.source_panel.cancel_scroll();
            self.output_panel.cancel_scroll();
            if self.sync_scroll {
                self.output_panel.align_to(&self.source_panel);
            }
        }
    }

    pub fn show(&mut self, ui: &mut egui::Ui) {
        self.poll();
        match self.dialog.poll() {
            Some(Ok(Outcome::Opened(text))) => self.replace_source(text),
            Some(Ok(Outcome::Exported)) => self.status = "Translation saved.",
            Some(Err(message)) => self.status = message,
            _ => {}
        }
        let enabled = matches!(self.dialog, Dialog::Idle);
        if !enabled {
            ui.disable();
        }
        let key =
            |modifiers, key| enabled && ui.input_mut(|input| input.consume_key(modifiers, key));
        let shifted = Modifiers::CTRL | Modifiers::SHIFT;
        if self.active.is_some() && key(Modifiers::NONE, Key::Escape) {
            self.stop();
        }
        let export = key(shifted, Key::S);
        let swap = key(Modifiers::CTRL, Key::S);
        let open = key(Modifiers::CTRL, Key::O);
        let translate = key(Modifiers::CTRL, Key::Enter);
        let clear = key(Modifiers::CTRL, Key::L);
        let copy = key(shifted, Key::C);
        self.paste_and_translate |= key(shifted, Key::V);

        self.languages(ui, swap);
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
            .inner
            || (translate && self.active.is_none());

        let height = (ui.available_height() - 98.0).max(60.0);
        let mut source_changed = false;
        ui.columns(2, |columns| {
            let source = &mut columns[0];
            let label = source
                .horizontal(|ui| {
                    let label = ui.label("Source text");
                    if ui
                        .button("Open…")
                        .on_hover_text("Open a text file (Ctrl+O)")
                        .clicked()
                        || open
                    {
                        self.dialog = Dialog::Requested(Action::Open);
                    }
                    label
                })
                .inner;
            let editor = self
                .source_panel
                .show(
                    source,
                    "source-text",
                    &mut self.source,
                    height,
                    self.font_delta,
                )
                .labelled_by(label.id);
            if editor.changed() {
                source_changed = true;
                self.summary = None;
                self.invalidate();
            }
            source.horizontal(|ui| {
                if ui
                    .add_enabled(!self.source.is_empty(), egui::Button::new("Clear"))
                    .on_hover_text("Ctrl+L")
                    .clicked()
                    || clear
                {
                    self.source.clear();
                    self.summary = None;
                    self.source_panel.reset();
                    self.invalidate();
                    editor.request_focus();
                    ui.ctx().request_repaint();
                }
                if ui.button("Paste").clicked() {
                    editor.request_focus();
                    ui.ctx()
                        .send_viewport_cmd(egui::ViewportCommand::RequestPaste);
                }
                self.paste_and_translate |= ui
                    .button("Paste & translate")
                    .on_hover_text("Replace source and translate (Ctrl+Shift+V)")
                    .clicked();
            });

            let output = &mut columns[1];
            let label = output
                .horizontal(|ui| {
                    let label = ui.label("Translated text");
                    if (ui
                        .add_enabled(self.complete, egui::Button::new("Export…"))
                        .on_hover_text("Save translation (Ctrl+Shift+S)")
                        .clicked()
                        || export)
                        && self.complete
                    {
                        self.dialog =
                            Dialog::Requested(Action::Export(Arc::clone(&self.translation)));
                    }
                    label
                })
                .inner;
            self.output_panel
                .show(
                    output,
                    "translated-text",
                    &mut self.translation.as_ref(),
                    height,
                    self.font_delta,
                )
                .labelled_by(label.id);
            output.allocate_ui_with_layout(
                egui::vec2(output.available_width(), output.spacing().interact_size.y),
                egui::Layout::right_to_left(egui::Align::Center),
                |ui| {
                    if (ui
                        .add_enabled(!self.translation.is_empty(), egui::Button::new("Copy"))
                        .on_hover_text("Ctrl+Shift+C")
                        .clicked()
                        || copy)
                        && !self.translation.is_empty()
                    {
                        ui.ctx().copy_text(self.translation.to_string());
                    }
                },
            );
        });
        if self.sync_scroll {
            Panel::synchronize(&mut self.source_panel, &mut self.output_panel, ui.ctx());
        }
        ui.horizontal(|ui| {
            let summary = self
                .summary
                .get_or_insert_with(|| source_summary(&self.source));
            ui.small(summary.as_str());
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui
                    .add_enabled(
                        self.worker.is_some() && self.active.is_none(),
                        egui::Button::new("Clear cache"),
                    )
                    .on_hover_text("Forget recent translations and reusable sections")
                    .clicked()
                    && let Some(worker) = &self.worker
                {
                    self.status = worker
                        .clear_cache()
                        .err()
                        .unwrap_or("Translation cache cleared.");
                    ui.ctx().request_repaint();
                }
            });
        });

        if translate && !self.paste_and_translate {
            self.start(ui.ctx());
        } else if source_changed
            && let Some(language) = self.source_language
            && self.worker.is_none()
            && self.source.len() <= translation::MAX_INPUT
            && !self.source.trim().is_empty()
        {
            self.ensure_worker(ui.ctx());
            if let Some(worker) = &self.worker {
                worker.prepare(language, self.target_language);
            }
        }
    }

    fn languages(&mut self, ui: &mut egui::Ui, swap: bool) {
        let previous_pair = (self.source_language, self.target_language);
        let mut swapped = false;
        ui.horizontal(|ui| {
            let picker_width = (ui.available_width() - 92.0) / 2.0;
            ui.vertical(|ui| {
                self.source_language = self.source_picker.show(
                    ui,
                    Picker::Source(self.detected),
                    self.source_language,
                    Some(self.target_language),
                    picker_width,
                );
            });
            ui.vertical(|ui| {
                ui.add_space(
                    ui.text_style_height(&egui::TextStyle::Body) + ui.spacing().item_spacing.y,
                );
                let can_swap = self
                    .source_language
                    .or(self.detected)
                    .is_some_and(|s| s != self.target_language);
                if (ui
                    .add_enabled(can_swap, egui::Button::new("⇄ Swap"))
                    .on_hover_text("Ctrl+S")
                    .clicked()
                    || swap)
                    && can_swap
                {
                    self.swap();
                    swapped = true;
                    ui.ctx().request_repaint();
                }
            });
            ui.vertical(|ui| {
                if let Some(language) = self.target_picker.show(
                    ui,
                    Picker::Target,
                    Some(self.target_language),
                    self.source_language,
                    picker_width,
                ) {
                    self.target_language = language;
                }
            });
        });
        if !swapped && previous_pair != (self.source_language, self.target_language) {
            self.invalidate();
        }
    }

    pub fn handle_requests(
        &mut self,
        ctx: &egui::Context,
        window: &Arc<Window>,
        clipboard: impl FnOnce() -> Option<String>,
    ) {
        if std::mem::take(&mut self.paste_and_translate) {
            self.translate_clipboard(clipboard(), ctx);
            ctx.request_repaint();
        }
        if let Err(message) = self.dialog.launch(window, ctx) {
            self.status = message;
            ctx.request_repaint();
        }
    }

    fn translate_clipboard(&mut self, text: Option<String>, ctx: &egui::Context) {
        let Some(text) = text else {
            self.status = "No text on the clipboard.";
            return;
        };
        if text.len() > translation::MAX_INPUT {
            self.status = "Clipboard text exceeds the 20,000-byte limit.";
        } else if text.trim().is_empty() || text.contains('\0') {
            self.status = "No usable text on the clipboard.";
        } else {
            self.replace_source(text);
            self.start(ctx);
        }
    }

    fn replace_source(&mut self, text: String) {
        self.invalidate();
        self.source = if text.contains("\r\n") {
            text.replace("\r\n", "\n")
        } else {
            text
        };
        self.summary = None;
        self.source_panel.reset();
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
        if self.source.len() > translation::MAX_INPUT || self.source.trim().is_empty() {
            return;
        }
        context.request_repaint();
        let source = match self.source_language {
            Some(language) => language,
            None => {
                self.detected = languages::detect(&self.source);
                let Some(language) = self.detected else {
                    self.status = "Could not detect the language. Choose it manually.";
                    return;
                };
                if language == self.target_language {
                    self.status = "Detected the target language. Choose a different target.";
                    return;
                }
                language
            }
        };
        self.ensure_worker(context);
        if let Some(worker) = &self.worker {
            match worker.start(&self.source, source, self.target_language) {
                Ok(job) => {
                    self.active = Some(job);
                    self.complete = false;
                    self.translation = Arc::default();
                    self.output_panel.reset();
                    self.status = "Waiting for the translator…";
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
                self.complete = true;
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
        self.detected = None;
        self.complete = false;
        self.output_panel.reset();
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
        let Some(source) = self.source_language.or(self.detected) else {
            return;
        };
        self.source_language = Some(self.target_language);
        self.target_language = source;
        self.detected = None;
        // Stop keeps partial text visible even after the job is gone.
        if !self.complete || self.translation.is_empty() {
            self.invalidate();
        } else {
            // Only the source is editable. Reuse its buffer for the swapped text.
            let output = std::mem::replace(&mut self.translation, Arc::from(self.source.as_str()));
            self.source.clear();
            self.source.push_str(&output);
            self.summary = None;
            self.source_panel.reset();
            self.output_panel.reset();
            self.status = "Ready";
        }
    }
}

impl Drop for Translator {
    fn drop(&mut self) {
        self.cancel_active();
    }
}

fn source_summary(text: &str) -> String {
    let chars = text.graphemes(true).count();
    let words = text.unicode_words().count();
    let remaining = translation::MAX_INPUT.abs_diff(text.len());
    let suffix = if text.len() > translation::MAX_INPUT {
        "over"
    } else {
        "left"
    };
    let plural = |n| if n == 1 { "" } else { "s" };
    format!(
        "{chars} character{} · {words} word{} · {remaining} byte{} {suffix}",
        plural(chars),
        plural(words),
        plural(remaining)
    )
}

enum Picker {
    Source(Option<Language>),
    Target,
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
        picker: Picker,
        mut language: Option<Language>,
        excluded: Option<Language>,
        width: f32,
    ) -> Option<Language> {
        let label = match picker {
            Picker::Source(Some(detected)) => ui.label(format!("Detected · {}", detected.name)),
            Picker::Source(None) => ui.label("Source language"),
            Picker::Target => ui.label("Target language"),
        };
        let popup = egui::ComboBox::from_id_salt(label.id)
            .selected_text(language.map_or("Detect language", |value| value.name))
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
                if matches!(picker, Picker::Source(_))
                    && "detect language".contains(&query.to_ascii_lowercase())
                {
                    found = true;
                    if ui
                        .selectable_value(&mut language, None, "Detect language")
                        .clicked()
                    {
                        ui.close();
                    }
                }
                for option in LANGUAGES {
                    if Some(option) == excluded || !option.matches(query) {
                        continue;
                    }
                    found = true;
                    if ui
                        .selectable_value(&mut language, Some(option), option.name)
                        .clicked()
                    {
                        ui.close();
                    }
                }
                if !found {
                    ui.label("No matching languages");
                }
            });
        self.open = popup.inner.is_some();
        popup.response.labelled_by(label.id);
        language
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
        let mut app = crate::app::LocalTranslate::default();
        app.translator.source = "Text to translate. ".repeat(100);
        let mut frame = context.run_ui(
            egui::RawInput {
                screen_rect: Some(bounds),
                ..Default::default()
            },
            |ui| {
                app.show(ui);
                assert!(ui.min_rect().max.x <= bounds.max.x);
            },
        );
        frame.textures_delta.clear();
        for label in [
            "Sync scroll",
            "Translate",
            "Open…",
            "Export…",
            "Paste & translate",
            "Clear cache",
        ] {
            assert!(button_in_bounds(&frame.shapes, label, bounds), "{label}");
        }
    }

    #[test]
    fn clipboard_validation_and_detection_precede_loading_models() {
        let ctx = egui::Context::default();
        let mut translator = Translator::default();
        translator.source = "Keep this".into();
        translator.source_language = None;
        for text in [None, Some(" ".into()), Some("é".repeat(10_001))] {
            translator.translate_clipboard(text, &ctx);
            assert_eq!(translator.source, "Keep this");
        }
        translator.translate_clipboard(
            Some("This is an English sentence.\r\nHere is another English sentence.".into()),
            &ctx,
        );
        assert_eq!(translator.detected, Some(ENGLISH));
        assert!(!translator.source.contains('\r'));
        assert!(translator.worker.is_none());
        assert_eq!(
            source_summary("e\u{301} tea"),
            "5 characters · 2 words · 19993 bytes left"
        );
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
        let shortcut = |modifiers| egui::Event::Key {
            key: Key::S,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers,
        };
        render(
            &mut translator,
            &context,
            920.0,
            vec![shortcut(Modifiers::CTRL | Modifiers::SHIFT)],
        );
        assert!(matches!(translator.dialog, Dialog::Idle));
        assert_eq!(translator.source_language, Some(DUTCH));
        render(
            &mut translator,
            &context,
            920.0,
            vec![shortcut(Modifiers::CTRL)],
        );
        assert_eq!(translator.source_language, Some(ENGLISH));
        assert_eq!(translator.source, "Een lange zin.");
        assert!(translator.translation.is_empty());
        drop(resume);
        Ok(())
    }

    #[test]
    fn resized_text_matches_default_editor_wrapping_and_style() {
        let context = egui::Context::default();
        let mut panel = Panel::default();
        let mut text = "Trein 14:35  \nUtrecht naar Amsterdam\n日本語".to_owned();
        for width in [340.0, 510.0, 80.0, 460.0, 95.0] {
            if width == 95.0 {
                text.push_str(" — next stop, Utrecht.");
            }
            let frame = context.run_ui(Default::default(), |ui| {
                ui.set_width(width);
                panel.show(ui, "test", &mut text, 160.0, 0.0);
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
        assert_eq!(translator.source_language, Some(ENGLISH));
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
        assert_eq!(translator.source_language, Some(ENGLISH));
        assert_eq!(translator.target_language, DUTCH);
        assert_eq!(translator.source, "Text to retain");
        assert!(translator.translation.is_empty());

        translator.translation = "Te bewaren tekst".into();
        translator.complete = true;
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
