use eframe::egui;

#[derive(Default)]
pub struct Dictionary {
    query: String,
}

impl Dictionary {
    pub fn show(&mut self, ui: &mut egui::Ui) {
        let label = ui.label("Search English");
        ui.add(
            egui::TextEdit::singleline(&mut self.query)
                .desired_width(ui.available_width())
                .hint_text("Word or phrase"),
        )
        .labelled_by(label.id);
        ui.label("Dictionary data unavailable.");
    }
}
