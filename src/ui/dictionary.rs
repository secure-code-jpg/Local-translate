use std::io;
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::thread;

use eframe::egui;

use crate::dictionary::{MAX_QUERY_BYTES, Meaning, WordNet};

#[derive(Default)]
enum Data {
    #[default]
    Unloaded,
    Loading(Receiver<io::Result<WordNet>>),
    Ready(Box<WordNet>),
    Failed,
}

#[derive(Default)]
pub struct Dictionary {
    query: String,
    data: Data,
}

impl Dictionary {
    pub fn show(&mut self, ui: &mut egui::Ui) {
        self.load(ui.ctx());
        let label = ui.label("Search English");
        let editor = ui
            .add(
                egui::TextEdit::singleline(&mut self.query)
                    .desired_width(ui.available_width())
                    .hint_text("Word or phrase"),
            )
            .labelled_by(label.id);

        match &self.data {
            Data::Unloaded | Data::Loading(_) => {
                ui.label("Loading WordNet…");
            }
            Data::Failed => {
                ui.label("WordNet files are missing or unreadable.");
                if ui.button("Retry").clicked() {
                    self.data = Data::Unloaded;
                    ui.ctx().request_repaint();
                }
            }
            Data::Ready(index) => {
                if self.query.len() > MAX_QUERY_BYTES {
                    ui.label("Enter a shorter word or phrase.");
                    return;
                }
                if self.query.trim().is_empty() {
                    ui.label("Type a word or phrase to look it up.");
                    return;
                }
                let suggestions = index.suggest(&self.query, 8);
                ui.horizontal_wrapped(|ui| {
                    for word in suggestions {
                        if ui.button(display(word)).clicked() {
                            self.query = display(word);
                            editor.request_focus();
                        }
                    }
                });
                match index.lookup(&self.query) {
                    Ok(meanings) if meanings.is_empty() => {
                        ui.label("No WordNet entries found.");
                    }
                    Ok(meanings) => {
                        egui::ScrollArea::vertical()
                            .id_salt("wordnet-results")
                            .show(ui, |ui| show_meanings(ui, &meanings))
                            .inner
                    }
                    Err(_) => {
                        ui.label("This WordNet entry could not be read.");
                    }
                }
            }
        }
    }

    fn load(&mut self, context: &egui::Context) {
        if matches!(self.data, Data::Unloaded) {
            let (send, receive) = mpsc::sync_channel(1);
            let repaint = context.clone();
            self.data = if thread::Builder::new()
                .name("wordnet-load".into())
                .spawn(move || {
                    let _ = send.send(WordNet::installed());
                    repaint.request_repaint();
                })
                .is_ok()
            {
                Data::Loading(receive)
            } else {
                Data::Failed
            };
        }
        if let Data::Loading(receive) = &self.data {
            match receive.try_recv() {
                Ok(Ok(index)) => self.data = Data::Ready(Box::new(index)),
                Ok(Err(_)) | Err(TryRecvError::Disconnected) => self.data = Data::Failed,
                Err(TryRecvError::Empty) => {}
            }
        }
    }
}

fn show_meanings(ui: &mut egui::Ui, meanings: &[Meaning<'_>]) {
    ui.style_mut().interaction.selectable_labels = true;
    let mut previous_pos = None;
    let mut previous_lemma = "";
    let mut number = 0;
    for meaning in meanings {
        if previous_pos != Some(meaning.pos) {
            ui.heading(meaning.pos.label());
            previous_pos = Some(meaning.pos);
            previous_lemma = "";
        }
        if previous_lemma != meaning.lemma {
            ui.label(egui::RichText::new(display(meaning.lemma)).strong());
            previous_lemma = meaning.lemma;
            number = 0;
        }
        number += 1;
        ui.label(format!("{number}. {}", meaning.definition));
        terms(ui, "Synonyms", &meaning.synonyms);
        terms(ui, "Antonyms", &meaning.antonyms);
        if !meaning.examples.is_empty() {
            ui.label(egui::RichText::new("Examples").strong());
            for example in &meaning.examples {
                ui.label(*example);
            }
        }
        ui.add_space(6.0);
    }
}

fn terms(ui: &mut egui::Ui, label: &str, terms: &[&str]) {
    if !terms.is_empty() {
        let terms = terms
            .iter()
            .map(|term| display(term))
            .collect::<Vec<_>>()
            .join(", ");
        ui.label(format!("{label}  {terms}"));
    }
}

fn display(word: &str) -> String {
    word.replace('_', " ")
}
