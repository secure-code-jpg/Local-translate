use eframe::egui;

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
    translator: Translator,
    dictionary: Dictionary,
}

impl eframe::App for LocalTranslate {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        egui::Frame::central_panel(ui.style()).show(ui, |ui| {
            ui.set_min_size(ui.available_size());
            ui.spacing_mut().item_spacing.y = 10.0;

            ui.horizontal(|ui| {
                ui.selectable_value(&mut self.mode, Mode::Translator, "Translator");
                ui.selectable_value(&mut self.mode, Mode::Dictionary, "Dictionary");
            });
            ui.separator();

            match self.mode {
                Mode::Translator => self.translator.show(ui),
                Mode::Dictionary => self.dictionary.show(ui),
            }
        });
    }
}
