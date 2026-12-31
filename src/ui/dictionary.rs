use std::collections::VecDeque;
#[cfg(test)]
use std::io;
use std::sync::mpsc::{self, Receiver, SyncSender, TryRecvError};
use std::thread;

use egui::text::{CCursor, CCursorRange};

use crate::dictionary::{MAX_QUERY_BYTES, Meaning, WordNet};

#[derive(Default)]
enum Data {
    #[default]
    Unloaded,
    Loading(Receiver<Worker>),
    Ready(Worker),
    Failed,
}

#[derive(Default)]
pub struct Dictionary {
    query: String,
    data: Data,
    history: History,
    scroll_to_top: bool,
}

#[derive(Default)]
struct History {
    words: VecDeque<String>,
    position: usize,
    typing: bool,
}

impl History {
    fn remember(&mut self, word: &str, typing: bool) {
        if word.is_empty() || word.len() > MAX_QUERY_BYTES {
            return;
        }
        if let Some(current) = self.words.get(self.position) {
            if current == word {
                self.typing &= typing;
                return;
            }
            // A prefix that happens to be a word isn't a separate visit.
            if typing && self.typing && word.starts_with(current) {
                word.clone_into(&mut self.words[self.position]);
                return;
            }
        }
        self.words.truncate(self.position + 1);
        if self.words.len() == 32 {
            self.words.pop_front();
        }
        self.words.push_back(word.to_owned());
        self.position = self.words.len() - 1;
        self.typing = typing;
    }

    fn navigation(&mut self, ui: &mut egui::Ui, query: &str) -> Option<&str> {
        let current = self.words.get(self.position);
        let back = current.is_some_and(|word| word != query || self.position > 0);
        let forward = self.position + 1 < self.words.len();
        let (left, right) = ui.input_mut(|input| {
            (
                input.consume_key(egui::Modifiers::ALT, egui::Key::ArrowLeft),
                input.consume_key(egui::Modifiers::ALT, egui::Key::ArrowRight),
            )
        });
        let left = ui
            .add_enabled(back, egui::Button::new("Back"))
            .on_hover_text("Alt+Left")
            .clicked()
            || left;
        let right = ui
            .add_enabled(forward, egui::Button::new("Forward"))
            .on_hover_text("Alt+Right")
            .clicked()
            || right;
        if left && back {
            if current.is_some_and(|word| word == query) {
                self.position -= 1;
            }
        } else if right && forward {
            self.position += 1;
        } else {
            return None;
        }
        self.typing = false;
        self.words.get(self.position).map(String::as_str)
    }
}

impl Dictionary {
    #[cfg(test)]
    pub(crate) fn is_ready(&self) -> bool {
        matches!(self.data, Data::Ready(_))
    }

    pub fn show(&mut self, ui: &mut egui::Ui) {
        self.load(ui.ctx());
        let (label, visit) = ui
            .horizontal(|ui| {
                (
                    ui.label("Search English"),
                    self.history.navigation(ui, &self.query),
                )
            })
            .inner;
        if let Some(word) = visit {
            word.clone_into(&mut self.query);
            self.scroll_to_top = true;
        }
        let editor = ui
            .add(
                egui::TextEdit::singleline(&mut self.query)
                    .char_limit(MAX_QUERY_BYTES + 1)
                    .desired_width(ui.available_width())
                    .hint_text("Word or phrase"),
            )
            .labelled_by(label.id);
        if visit.is_some() {
            focus_query(&editor, &self.query);
        }
        if editor.changed() {
            self.scroll_to_top = true;
        }
        if editor.lost_focus() {
            self.history.typing = false;
        }

        match &mut self.data {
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
            Data::Ready(worker) => {
                if self.query.len() > MAX_QUERY_BYTES {
                    ui.label("Enter a shorter word or phrase.");
                    return;
                }
                if self.query.trim().is_empty() {
                    ui.label("Type a word or phrase to look it up.");
                    return;
                }
                let search = match worker.search(&self.query) {
                    Ok(Some(search)) => search,
                    Ok(None) => return,
                    Err(()) => {
                        self.data = Data::Failed;
                        ui.ctx().request_repaint();
                        return;
                    }
                };
                if search.lines.as_ref().is_some_and(|lines| !lines.is_empty()) {
                    self.history.remember(&self.query, true);
                }
                if let Some(word) = search.show(ui, std::mem::take(&mut self.scroll_to_top)) {
                    self.history.remember(word, false);
                    word.clone_into(&mut self.query);
                    self.scroll_to_top = true;
                    focus_query(&editor, &self.query);
                }
            }
        }
    }

    fn load(&mut self, context: &egui::Context) {
        if matches!(self.data, Data::Unloaded) {
            let (send, receive) = mpsc::sync_channel(1);
            let repaint = context.clone();
            self.data = if thread::Builder::new()
                .name("wordnet".into())
                .spawn(move || {
                    let Ok(mut index) = WordNet::installed() else {
                        drop(send);
                        super::repaint_for_worker(&repaint);
                        return;
                    };
                    let (requests, queries) = mpsc::sync_channel(1);
                    let (results, replies) = mpsc::sync_channel(1);
                    if send
                        .send(Worker {
                            requests,
                            replies,
                            waiting: false,
                            last: None,
                        })
                        .is_err()
                    {
                        return;
                    }
                    super::repaint_for_worker(&repaint);
                    while let Ok(query) = queries.recv() {
                        if results.send(Search::new(&mut index, query)).is_err() {
                            break;
                        }
                        super::repaint_for_worker(&repaint);
                    }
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
                Ok(worker) => self.data = Data::Ready(worker),
                Err(TryRecvError::Disconnected) => self.data = Data::Failed,
                Err(TryRecvError::Empty) => {}
            }
        }
    }
}

fn focus_query(editor: &egui::Response, query: &str) {
    let mut state = egui::TextEdit::load_state(&editor.ctx, editor.id).unwrap_or_default();
    state
        .cursor
        .set_char_range(Some(CCursorRange::one(CCursor::end_of_str(query))));
    state.store(&editor.ctx, editor.id);
    editor.request_focus();
    editor.ctx.request_repaint();
}

struct Search {
    query: String,
    suggestions: Vec<String>,
    corrections: bool,
    lines: Option<Vec<Line>>,
}

enum Line {
    Heading(&'static str),
    Bold(String),
    Text(String),
    Terms(&'static str, Vec<String>),
    Space,
}

struct Worker {
    requests: SyncSender<String>,
    replies: Receiver<Search>,
    waiting: bool,
    last: Option<Search>,
}

impl Worker {
    // At most one lookup is in flight. The editor holds the latest pending
    // query, so intermediate keystrokes never accumulate behind a slow read.
    fn search(&mut self, query: &str) -> Result<Option<&Search>, ()> {
        if self.waiting {
            match self.replies.try_recv() {
                Ok(result) => {
                    self.waiting = false;
                    self.last = Some(result);
                }
                Err(TryRecvError::Empty) => return Ok(None),
                Err(TryRecvError::Disconnected) => return Err(()),
            }
        }
        if self
            .last
            .as_ref()
            .is_some_and(|search| search.query == query)
        {
            return Ok(self.last.as_ref());
        }
        self.requests.try_send(query.to_owned()).map_err(|_| ())?;
        self.waiting = true;
        Ok(None)
    }
}

impl Search {
    fn new(index: &mut WordNet, query: String) -> Self {
        let (mut suggestions, meanings) = index.search(&query);
        let lines = meanings.ok().map(format_meanings);
        let corrections = suggestions.is_empty() && lines.as_ref().is_some_and(Vec::is_empty);
        if corrections {
            suggestions = index.corrections(&query);
        }
        Self {
            suggestions,
            corrections,
            lines,
            query,
        }
    }

    fn show(&self, ui: &mut egui::Ui, reset: bool) -> Option<&str> {
        let mut selected = None;
        if !self.suggestions.is_empty() {
            ui.horizontal_wrapped(|ui| {
                if self.corrections {
                    ui.label("Did you mean");
                }
                for word in &self.suggestions {
                    if ui.button(word.as_str()).clicked() {
                        selected = Some(word.as_str());
                    }
                }
            });
        }
        match &self.lines {
            Some(lines) if lines.is_empty() => {
                ui.label("No WordNet entries found.");
            }
            Some(lines) => {
                let mut area = egui::ScrollArea::vertical().id_salt("wordnet-results");
                if reset {
                    area = area.vertical_scroll_offset(0.0);
                }
                selected = area.show(ui, |ui| show_lines(ui, lines)).inner.or(selected);
            }
            None => {
                ui.label("This WordNet entry could not be read.");
            }
        }
        selected
    }
}

fn format_meanings(meanings: &[Meaning]) -> Vec<Line> {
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
            lines.push(Line::Bold(display(&meaning.lemma)));
            previous_lemma = &meaning.lemma;
            number = 0;
        }
        number += 1;
        lines.push(Line::Text(format!("{number}. {}", meaning.definition)));
        append_terms(&mut lines, "Synonyms", &meaning.synonyms);
        append_terms(&mut lines, "Antonyms", &meaning.antonyms);
        if !meaning.examples.is_empty() {
            lines.push(Line::Bold("Examples".to_owned()));
            lines.extend(meaning.examples.iter().cloned().map(Line::Text));
        }
        lines.push(Line::Space);
    }
    lines
}

fn append_terms(lines: &mut Vec<Line>, label: &'static str, terms: &[String]) {
    if !terms.is_empty() {
        lines.push(Line::Terms(
            label,
            terms.iter().map(|word| display(word)).collect(),
        ));
    }
}

fn show_lines<'a>(ui: &mut egui::Ui, lines: &'a [Line]) -> Option<&'a str> {
    let mut selected = None;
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
            Line::Terms(label, terms) => {
                ui.horizontal_wrapped(|ui| {
                    ui.label(*label);
                    for word in terms {
                        if word.len() > MAX_QUERY_BYTES {
                            ui.label(word);
                        } else if ui.link(word).clicked() {
                            selected = Some(word.as_str());
                        }
                    }
                });
            }
            Line::Space => ui.add_space(6.0),
        }
    }
    selected
}

fn display(word: &str) -> String {
    word.replace('_', " ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn history_skips_typed_prefixes_and_branches_after_back() {
        let ctx = egui::Context::default();
        let mut history = History::default();
        history.remember("ice", true);
        history.remember("ice cream", true);
        history.remember("dessert", false);
        let mut query = "dessert".to_owned();
        for (key, expected) in [
            (egui::Key::ArrowLeft, "ice cream"),
            (egui::Key::ArrowRight, "dessert"),
            (egui::Key::ArrowLeft, "ice cream"),
        ] {
            let input = egui::RawInput {
                events: vec![egui::Event::Key {
                    key,
                    physical_key: None,
                    pressed: true,
                    repeat: false,
                    modifiers: egui::Modifiers::ALT,
                }],
                ..Default::default()
            };
            ctx.run_ui(input, |ui| {
                if let Some(word) = history.navigation(ui, &query) {
                    word.clone_into(&mut query);
                }
            })
            .drop_without_applying_deltas();
            assert_eq!(query, expected);
        }
        history.remember("sorbet", false);
        assert_eq!(history.words, ["ice cream", "sorbet"]);
    }

    #[test]
    #[ignore = "requires the prepared WordNet files"]
    fn typing_after_a_suggestion_appends_to_the_selected_phrase() -> io::Result<()> {
        let context = egui::Context::default();
        let mut dictionary = Dictionary::default();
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
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
        let suggestion = loop {
            if let Some(pos) = render(vec![]) {
                break pos;
            }
            assert!(
                std::time::Instant::now() < deadline,
                "missing ice cream button"
            );
            thread::sleep(std::time::Duration::from_millis(5));
        };
        for pressed in [true, false] {
            render(click(suggestion, pressed));
        }
        render(vec![egui::Event::Text("s".into())]);
        assert_eq!(dictionary.query, "ice creams");
        Ok(())
    }

    #[test]
    fn only_the_latest_query_can_reach_the_screen() {
        let (requests, received) = mpsc::sync_channel(1);
        let (results, replies) = mpsc::sync_channel(1);
        let mut worker = Worker {
            requests,
            replies,
            last: None,
            waiting: false,
        };
        for query in ["i", "ic", "ice", "ice c", "ice cr"] {
            assert!(worker.search(query).unwrap().is_none());
        }
        assert_eq!(received.try_recv().unwrap(), "i");
        for query in ["i", "ice cream"] {
            results
                .send(Search {
                    query: query.into(),
                    suggestions: vec![],
                    corrections: false,
                    lines: Some(vec![]),
                })
                .unwrap();
            let current = worker.search("ice cream").unwrap();
            if query == "i" {
                assert!(current.is_none());
                assert_eq!(received.try_recv().unwrap(), "ice cream");
            } else {
                assert_eq!(current.unwrap().query, "ice cream");
            }
        }
        assert!(worker.search("ice cream").unwrap().is_some());
        assert!(received.try_recv().is_err());
    }

    #[test]
    #[ignore = "requires the prepared WordNet files"]
    fn rapid_dictionary_input() {
        use std::time::{Duration, Instant};
        let context = egui::Context::default();
        let mut dictionary = Dictionary::default();
        let render = |dictionary: &mut Dictionary, events| {
            let frame = context.run_ui(
                egui::RawInput {
                    events,
                    ..Default::default()
                },
                |ui| dictionary.show(ui),
            );
            frame.drop_without_applying_deltas();
        };
        let deadline = Instant::now() + Duration::from_secs(10);
        while !dictionary.is_ready() {
            assert!(Instant::now() < deadline);
            render(&mut dictionary, vec![]);
            thread::sleep(Duration::from_millis(2));
        }
        for pressed in [true, false] {
            let pos = egui::pos2(60.0, 28.0);
            render(
                &mut dictionary,
                vec![
                    egui::Event::PointerMoved(pos),
                    egui::Event::PointerButton {
                        pos,
                        button: egui::PointerButton::Primary,
                        pressed,
                        modifiers: egui::Modifiers::NONE,
                    },
                ],
            );
        }
        crate::ui::measure_typing("ice cream", |event| render(&mut dictionary, vec![event]));
        assert_eq!(dictionary.query, "ice cream");
        loop {
            render(&mut dictionary, vec![]);
            if let Data::Ready(worker) = &dictionary.data
                && let Some(search) = &worker.last
                && search.query == dictionary.query
                && search.lines.as_ref().is_some_and(|lines| {
                    lines
                        .iter()
                        .any(|line| matches!(line, Line::Bold(word) if word == "ice cream"))
                })
            {
                break;
            }
            assert!(Instant::now() < deadline);
            thread::sleep(Duration::from_millis(2));
        }
        render(
            &mut dictionary,
            vec![egui::Event::Paste("字".repeat(50_000))],
        );
        assert!(dictionary.query.len() > MAX_QUERY_BYTES);
        assert!(dictionary.query.chars().count() <= MAX_QUERY_BYTES + 1);
    }
}
