use crate::translation;

#[derive(Default)]
pub(super) struct Panel {
    unwrapped_width: Option<f32>,
    offset: f32,
    range: f32,
    next_offset: Option<f32>,
    moved: bool,
    resized: bool,
}

impl Panel {
    pub fn reset(&mut self) {
        self.next_offset = Some(0.0);
        self.unwrapped_width = None;
    }

    pub fn cancel_scroll(&mut self) {
        self.next_offset = None;
    }

    pub fn align_to(&mut self, other: &Self) {
        if other.range > 0.0 {
            self.next_offset = Some(self.range * (other.offset / other.range).clamp(0.0, 1.0));
        }
    }

    pub fn show(
        &mut self,
        ui: &mut egui::Ui,
        id: &str,
        text: &mut dyn egui::TextBuffer,
        height: f32,
        font_delta: f32,
    ) -> egui::Response {
        let mut layout = |ui: &egui::Ui, buffer: &dyn egui::TextBuffer, available: f32| {
            let mut font = egui::TextStyle::Body.resolve(ui.style());
            font.size += font_delta;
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
                let fits = self.unwrapped_width.is_some_and(|width| width < available);
                let mut galley = measure(if fits { f32::INFINITY } else { available });
                self.unwrapped_width = Some(galley.intrinsic_size().x);
                if fits && galley.intrinsic_size().x >= available {
                    galley = measure(available);
                }
                galley
            })
        };
        let width = ui.available_width();

        let mut scroll = egui::ScrollArea::vertical().id_salt(id).max_height(height);
        let requested = self.next_offset.take();
        if let Some(offset) = requested {
            scroll = scroll.vertical_scroll_offset(offset);
        }
        let area = scroll.show(ui, |ui| {
            ui.add_sized(
                [width, height],
                egui::TextEdit::multiline(text)
                    // One excess character keeps oversized pastes visibly invalid.
                    .char_limit(translation::MAX_INPUT + 1)
                    .desired_width(width)
                    .layouter(&mut layout),
            )
        });
        let range = (area.content_size.y - area.inner_rect.height()).max(0.0);
        let offset = area.state.clamped_offset().y;
        self.resized = range != self.range;
        self.moved = requested.is_none() && (self.offset - offset).abs() > 0.01;
        self.range = range;
        self.offset = offset;
        area.inner
    }

    // Keep the same fraction of each panel visible despite different line
    // counts. A programmatic move must not scroll the other panel back.
    pub fn synchronize(source: &mut Self, output: &mut Self, ctx: &egui::Context) {
        if source.range <= 0.0 || output.range <= 0.0 {
            return;
        }
        let (from, to) = if output.moved && !output.resized && !source.moved {
            (output, source)
        } else if source.moved || source.resized || output.resized {
            (source, output)
        } else {
            return;
        };
        if (to.range * (from.offset / from.range) - to.offset).abs() >= 0.5 {
            to.align_to(from);
            ctx.request_repaint();
        }
    }
}

#[test]
fn scrolling_either_pane_keeps_different_lengths_aligned() {
    use super::{Translator, tests::render};
    use egui::{Event, MouseWheelSource, MouseWheelUnit, TouchPhase};
    let ctx = egui::Context::default();
    let mut app = Translator::default();
    app.source = "Source\n".repeat(120);
    app.translation = "Output\n".repeat(200).into();
    render(&mut app, &ctx, 920.0, vec![]);
    let mut last = 0.0;
    for x in [100.0, 640.0] {
        render(
            &mut app,
            &ctx,
            920.0,
            vec![
                Event::PointerMoved(egui::pos2(x, 230.0)),
                Event::MouseWheel {
                    unit: MouseWheelUnit::Point,
                    delta: egui::vec2(0.0, -80.0),
                    phase: TouchPhase::Move,
                    source: MouseWheelSource::Unknown,
                    modifiers: egui::Modifiers::NONE,
                },
            ],
        );
        for _ in 0..20 {
            render(&mut app, &ctx, 920.0, vec![]);
        }
        let source = app.source_panel.offset / app.source_panel.range;
        let output = app.output_panel.offset / app.output_panel.range;
        assert!(
            source > last && (source - output).abs() < 0.002,
            "{x}: {source} / {output}"
        );
        last = source;
    }
}
