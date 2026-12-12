use std::io;
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::thread;

use eframe::egui;
use egui::text::{CCursor, CCursorRange};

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
    search: Option<Search>,
}

impl Dictionary {
    #[cfg(test)]
    pub(crate) fn is_ready(&self) -> bool {
        matches!(self.data, Data::Ready(_))
    }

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
                    self.search = None;
                    ui.label("Enter a shorter word or phrase.");
                    return;
                }
                if self.query.trim().is_empty() {
                    self.search = None;
                    ui.label("Type a word or phrase to look it up.");
                    return;
                }
                let search = cached_search(&mut self.search, index, &self.query);
                ui.horizontal_wrapped(|ui| {
                    for word in &search.suggestions {
                        if ui.button(word.as_str()).clicked() {
                            self.query.clone_from(word);
                            let mut state =
                                egui::TextEdit::load_state(ui.ctx(), editor.id).unwrap_or_default();
                            let end = CCursor::end_of_str(&self.query);
                            state.cursor.set_char_range(Some(CCursorRange::one(end)));
                            state.store(ui.ctx(), editor.id);
                            editor.request_focus();
                            ui.ctx().request_repaint();
                        }
                    }
                });
                let search = cached_search(&mut self.search, index, &self.query);
                match &search.lines {
                    Some(lines) if lines.is_empty() => {
                        ui.label("No WordNet entries found.");
                    }
                    Some(lines) => {
                        egui::ScrollArea::vertical()
                            .id_salt("wordnet-results")
                            .show(ui, |ui| show_lines(ui, lines))
                            .inner
                    }
                    None => {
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

struct Search {
    query: String,
    suggestions: Vec<String>,
    lines: Option<Vec<Line>>,
}

enum Line {
    Heading(&'static str),
    Bold(String),
    Text(String),
    Space,
}

fn cached_search<'a>(cache: &'a mut Option<Search>, index: &WordNet, query: &str) -> &'a Search {
    if cache.as_ref().is_some_and(|search| search.query != query) {
        *cache = None;
    }
    cache.get_or_insert_with(|| Search {
        query: query.to_owned(),
        suggestions: index.suggest(query, 8).into_iter().map(display).collect(),
        lines: index.lookup(query).ok().map(format_meanings),
    })
}

fn format_meanings(meanings: Vec<Meaning<'_>>) -> Vec<Line> {
    let mut lines = Vec::new();
    let mut previous_pos = None;
    let mut previous_lemma = "";
    let mut number = 0;
    for meaning in meanings {
        if previous_pos != Some(meaning.pos) {
            lines.push(Line::Heading(meaning.pos.label()));
            previous_pos = Some(meaning.pos);
            previous_lemma = "";
        }
        if previous_lemma != meaning.lemma {
            lines.push(Line::Bold(display(meaning.lemma)));
            previous_lemma = meaning.lemma;
            number = 0;
        }
        number += 1;
        lines.push(Line::Text(format!("{number}. {}", meaning.definition)));
        append_terms(&mut lines, "Synonyms", &meaning.synonyms);
        append_terms(&mut lines, "Antonyms", &meaning.antonyms);
        if !meaning.examples.is_empty() {
            lines.push(Line::Bold("Examples".to_owned()));
            lines.extend(
                meaning
                    .examples
                    .into_iter()
                    .map(|example| Line::Text(example.to_owned())),
            );
        }
        lines.push(Line::Space);
    }
    lines
}

fn append_terms(lines: &mut Vec<Line>, label: &str, terms: &[&str]) {
    if let Some((first, rest)) = terms.split_first() {
        let mut line = format!("{label}  {first}");
        for term in rest {
            line.push_str(", ");
            line.push_str(term);
        }
        lines.push(Line::Text(display(&line)));
    }
}

fn show_lines(ui: &mut egui::Ui, lines: &[Line]) {
    ui.style_mut().interaction.selectable_labels = true;
    for line in lines {
        match line {
            Line::Heading(text) => {
                ui.heading(*text);
            }
            Line::Bold(text) => {
                ui.label(egui::RichText::new(text.as_str()).strong());
            }
            Line::Text(text) => {
                ui.label(text.as_str());
            }
            Line::Space => ui.add_space(6.0),
        }
    }
}

fn display(word: &str) -> String {
    word.replace('_', " ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[ignore = "requires the prepared WordNet files"]
    fn typing_after_a_suggestion_appends_to_the_selected_phrase() -> io::Result<()> {
        let context = egui::Context::default();
        let mut dictionary = Dictionary {
            data: Data::Ready(Box::new(WordNet::installed()?)),
            ..Default::default()
        };
        let mut render = |events| {
            let frame = context.run_ui(
                egui::RawInput {
                    events,
                    ..Default::default()
                },
                |ui| dictionary.show(ui),
            );
            let suggestion = frame.shapes.iter().find_map(|shape| {
                if let egui::Shape::Text(text) = &shape.shape
                    && text.galley.text() == "ice cream"
                {
                    Some(text.galley.rect.translate(text.pos.to_vec2()).center())
                } else {
                    None
                }
            });
            frame.drop_without_applying_deltas();
            suggestion
        };
        let click = |pos, pressed| {
            vec![
                egui::Event::PointerMoved(pos),
                egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed,
                    modifiers: egui::Modifiers::NONE,
                },
            ]
        };
        render(vec![]);
        for pressed in [true, false] {
            render(click(egui::pos2(60.0, 28.0), pressed));
        }
        render(vec![egui::Event::Text("ice cr".into())]);
        let suggestion =
            render(vec![]).ok_or_else(|| io::Error::other("missing ice cream button"))?;
        for pressed in [true, false] {
            render(click(suggestion, pressed));
        }
        render(vec![egui::Event::Text("s".into())]);
        assert_eq!(dictionary.query, "ice creams");
        Ok(())
    }

    #[test]
    #[ignore = "requires the prepared WordNet files"]
    fn dictionary_cache_refreshes_when_a_suggestion_changes_the_query() -> io::Result<()> {
        let index = WordNet::installed()?;
        let mut cache = None;
        let search = cached_search(&mut cache, &index, "ice cr");
        let suggestion = search
            .suggestions
            .iter()
            .find(|word| word.as_str() == "ice cream")
            .cloned()
            .ok_or_else(|| io::Error::other("expected an ice cream suggestion"))?;
        assert!(search.lines.as_ref().is_some_and(Vec::is_empty));

        let matches = cached_search(&mut cache, &index, &suggestion);
        assert!(matches.lines.as_ref().is_some_and(|lines| {
            lines
                .iter()
                .any(|line| matches!(line, Line::Bold(word) if word == "ice cream"))
        }));
        assert!(
            cached_search(&mut cache, &index, "notarealwordxyz")
                .lines
                .as_ref()
                .is_some_and(Vec::is_empty)
        );
        Ok(())
    }
}
