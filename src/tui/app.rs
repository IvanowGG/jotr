//! TUI state and key handling. Pure logic (no terminal I/O) so it can be unit tested.

use crate::note::Note;
use crate::search::{self, Filter, Hit};
use crate::store::{self, DEFAULT_NOTEBOOK, Store};
use anyhow::Result;
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use std::path::PathBuf;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Focus {
    Notebooks,
    Notes,
    Preview,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Mode {
    Normal,
    Search,
    NewNote,
    ConfirmDelete,
    TagPicker,
    Help,
}

/// What the event loop must do after a key press.
#[derive(Debug, PartialEq, Eq)]
pub enum Action {
    None,
    Edit(PathBuf),
    Quit,
}

pub struct App {
    pub store: Store,
    pub notes: Vec<Note>,
    /// `(name, count)`; index 0 is the virtual "All notes" entry.
    pub notebooks: Vec<(String, usize)>,
    pub tags: Vec<(String, usize)>,
    pub nb_index: usize,
    pub tag_index: usize,
    pub filter: Filter,
    pub hits: Vec<Hit>,
    pub selected: usize,
    pub focus: Focus,
    pub mode: Mode,
    pub input: String,
    pub scroll: u16,
    pub status: Option<String>,
}

pub const ALL: &str = "All notes";

impl App {
    pub fn new(store: Store) -> Result<Self> {
        let mut app = App {
            store,
            notes: Vec::new(),
            notebooks: Vec::new(),
            tags: Vec::new(),
            nb_index: 0,
            tag_index: 0,
            filter: Filter::default(),
            hits: Vec::new(),
            selected: 0,
            focus: Focus::Notes,
            mode: Mode::Normal,
            input: String::new(),
            scroll: 0,
            status: None,
        };
        app.reload()?;
        Ok(app)
    }

    /// Re-reads the notes folder, keeping the selection on the same note when possible.
    pub fn reload(&mut self) -> Result<()> {
        let keep = self.current().map(|n| n.path.clone());
        self.notes = self.store.load()?;
        let books = self.store.notebooks(&self.notes);
        self.notebooks = std::iter::once((ALL.to_string(), self.notes.len()))
            .chain(books)
            .collect();
        self.tags = store::tag_counts(&self.notes).into_iter().collect();
        if self.nb_index >= self.notebooks.len() {
            self.nb_index = 0;
        }
        self.refilter();
        if let Some(path) = keep {
            self.select_path(&path);
        }
        Ok(())
    }

    pub fn select_path(&mut self, path: &std::path::Path) {
        if let Some(pos) = self
            .hits
            .iter()
            .position(|h| self.notes[h.index].path == path)
        {
            self.selected = pos;
        }
    }

    pub fn refilter(&mut self) {
        self.filter.notebook = match self.nb_index {
            0 => None,
            i => self.notebooks.get(i).map(|(n, _)| n.clone()),
        };
        self.hits = search::filter(&self.notes, &self.filter);
        if self.selected >= self.hits.len() {
            self.selected = self.hits.len().saturating_sub(1);
        }
        self.scroll = 0;
    }

    pub fn current(&self) -> Option<&Note> {
        self.hits.get(self.selected).map(|h| &self.notes[h.index])
    }

    fn move_selection(&mut self, delta: isize) {
        match self.focus {
            Focus::Notebooks => {
                let len = self.notebooks.len();
                if len > 0 {
                    self.nb_index = step(self.nb_index, delta, len);
                    self.selected = 0;
                    self.refilter();
                }
            }
            Focus::Notes => {
                if !self.hits.is_empty() {
                    self.selected = step(self.selected, delta, self.hits.len());
                    self.scroll = 0;
                }
            }
            Focus::Preview => {
                self.scroll = if delta < 0 {
                    self.scroll.saturating_sub(delta.unsigned_abs() as u16)
                } else {
                    self.scroll.saturating_add(delta as u16)
                };
            }
        }
    }

    fn notebook_for_new(&self) -> String {
        match self.nb_index {
            0 => DEFAULT_NOTEBOOK.to_string(),
            i => self.notebooks[i].0.clone(),
        }
    }

    /// Handles one key press.
    pub fn handle_key(&mut self, key: KeyEvent) -> Action {
        if key.modifiers.contains(KeyModifiers::CONTROL) && key.code == KeyCode::Char('c') {
            return Action::Quit;
        }
        match self.mode {
            Mode::Normal => self.normal_key(key),
            Mode::Search => self.search_key(key),
            Mode::NewNote => self.new_note_key(key),
            Mode::ConfirmDelete => self.confirm_key(key),
            Mode::TagPicker => self.tag_key(key),
            Mode::Help => {
                self.mode = Mode::Normal;
                Action::None
            }
        }
    }

    fn normal_key(&mut self, key: KeyEvent) -> Action {
        self.status = None;
        match key.code {
            KeyCode::Char('q') => return Action::Quit,
            KeyCode::Tab | KeyCode::Right | KeyCode::Char('l') => {
                self.focus = match self.focus {
                    Focus::Notebooks => Focus::Notes,
                    Focus::Notes => Focus::Preview,
                    Focus::Preview => Focus::Notebooks,
                }
            }
            KeyCode::BackTab | KeyCode::Left | KeyCode::Char('h') => {
                self.focus = match self.focus {
                    Focus::Notebooks => Focus::Preview,
                    Focus::Notes => Focus::Notebooks,
                    Focus::Preview => Focus::Notes,
                }
            }
            KeyCode::Down | KeyCode::Char('j') => self.move_selection(1),
            KeyCode::Up | KeyCode::Char('k') => self.move_selection(-1),
            KeyCode::PageDown => self.move_selection(10),
            KeyCode::PageUp => self.move_selection(-10),
            KeyCode::Char('g') | KeyCode::Home => self.move_selection(isize::MIN / 2),
            KeyCode::Char('G') | KeyCode::End => self.move_selection(isize::MAX / 2),
            KeyCode::Char('/') => {
                self.mode = Mode::Search;
                self.input = self.filter.query.clone();
                self.focus = Focus::Notes;
            }
            KeyCode::Char('t') => {
                if self.tags.is_empty() {
                    self.status =
                        Some("No tags yet: add `tags: [..]` or #hashtags to a note".into());
                } else {
                    self.mode = Mode::TagPicker;
                    let current = self.filter.tag.as_ref();
                    self.tag_index = self
                        .tags
                        .iter()
                        .position(|(t, _)| Some(t) == current)
                        .unwrap_or(0);
                }
            }
            KeyCode::Char('T') => {
                self.filter.tag = None;
                self.refilter();
            }
            KeyCode::Char('n') => {
                self.mode = Mode::NewNote;
                self.input.clear();
            }
            KeyCode::Char('d') | KeyCode::Delete => {
                if self.current().is_some() {
                    self.mode = Mode::ConfirmDelete;
                }
            }
            KeyCode::Enter | KeyCode::Char('e') => {
                if self.focus == Focus::Notebooks {
                    self.focus = Focus::Notes;
                } else if let Some(n) = self.current() {
                    return Action::Edit(n.path.clone());
                }
            }
            KeyCode::Char('r') => {
                if let Err(e) = self.reload() {
                    self.status = Some(format!("reload failed: {e:#}"));
                } else {
                    self.status = Some(format!("Reloaded {} notes", self.notes.len()));
                }
            }
            KeyCode::Esc => {
                self.filter.query.clear();
                self.filter.tag = None;
                self.refilter();
            }
            KeyCode::Char('?') => self.mode = Mode::Help,
            _ => {}
        }
        Action::None
    }

    fn search_key(&mut self, key: KeyEvent) -> Action {
        match key.code {
            KeyCode::Esc => {
                self.input.clear();
                self.filter.query.clear();
                self.mode = Mode::Normal;
                self.refilter();
            }
            KeyCode::Enter => self.mode = Mode::Normal,
            KeyCode::Down => self.move_selection(1),
            KeyCode::Up => self.move_selection(-1),
            KeyCode::Backspace => {
                self.input.pop();
                self.filter.query = self.input.clone();
                self.selected = 0;
                self.refilter();
            }
            KeyCode::Char(c) => {
                self.input.push(c);
                self.filter.query = self.input.clone();
                self.selected = 0;
                self.refilter();
            }
            _ => {}
        }
        Action::None
    }

    fn new_note_key(&mut self, key: KeyEvent) -> Action {
        match key.code {
            KeyCode::Esc => {
                self.input.clear();
                self.mode = Mode::Normal;
            }
            KeyCode::Enter => {
                let title = self.input.trim().to_string();
                self.mode = Mode::Normal;
                self.input.clear();
                if title.is_empty() {
                    return Action::None;
                }
                let tags: Vec<String> = self.filter.tag.iter().cloned().collect();
                match self
                    .store
                    .create(&self.notebook_for_new(), &title, &tags, "")
                {
                    Ok(note) => {
                        let path = note.path.clone();
                        self.filter.query.clear();
                        let _ = self.reload();
                        self.select_path(&path);
                        self.status = Some(format!("Created {}", note.id));
                        return Action::Edit(path);
                    }
                    Err(e) => self.status = Some(format!("error: {e:#}")),
                }
            }
            KeyCode::Backspace => {
                self.input.pop();
            }
            KeyCode::Char(c) => self.input.push(c),
            _ => {}
        }
        Action::None
    }

    fn confirm_key(&mut self, key: KeyEvent) -> Action {
        self.mode = Mode::Normal;
        if matches!(key.code, KeyCode::Char('y') | KeyCode::Char('Y'))
            && let Some(note) = self.current().cloned()
        {
            match self.store.delete(&note) {
                Ok(()) => {
                    self.status = Some(format!("Deleted {}", note.id));
                    let _ = self.reload();
                }
                Err(e) => self.status = Some(format!("error: {e:#}")),
            }
        }
        Action::None
    }

    fn tag_key(&mut self, key: KeyEvent) -> Action {
        match key.code {
            KeyCode::Esc | KeyCode::Char('q') => self.mode = Mode::Normal,
            KeyCode::Down | KeyCode::Char('j') => {
                self.tag_index = step(self.tag_index, 1, self.tags.len())
            }
            KeyCode::Up | KeyCode::Char('k') => {
                self.tag_index = step(self.tag_index, -1, self.tags.len())
            }
            KeyCode::Enter => {
                self.filter.tag = self.tags.get(self.tag_index).map(|(t, _)| t.clone());
                self.mode = Mode::Normal;
                self.selected = 0;
                self.refilter();
            }
            _ => {}
        }
        Action::None
    }
}

fn step(current: usize, delta: isize, len: usize) -> usize {
    let max = len.saturating_sub(1) as isize;
    (current as isize).saturating_add(delta).clamp(0, max) as usize
}

#[cfg(test)]
mod tests {
    use super::*;
    use crossterm::event::KeyEvent;

    fn key(c: KeyCode) -> KeyEvent {
        KeyEvent::new(c, KeyModifiers::NONE)
    }

    fn app() -> (tempfile::TempDir, App) {
        let dir = tempfile::tempdir().unwrap();
        let s = Store::new(dir.path());
        s.create(
            "work",
            "Sprint planning",
            &["work".into()],
            "Estimate #backend",
        )
        .unwrap();
        s.create("home", "Groceries", &[], "milk and eggs").unwrap();
        s.create("inbox", "Random idea", &[], "a #backend cache")
            .unwrap();
        let app = App::new(s).unwrap();
        (dir, app)
    }

    fn type_str(app: &mut App, s: &str) {
        for c in s.chars() {
            app.handle_key(key(KeyCode::Char(c)));
        }
    }

    #[test]
    fn lists_all_notes_and_notebooks() {
        let (_d, app) = app();
        assert_eq!(app.hits.len(), 3);
        let names: Vec<&str> = app.notebooks.iter().map(|(n, _)| n.as_str()).collect();
        assert_eq!(names, [ALL, "home", "inbox", "work"]);
    }

    #[test]
    fn notebook_navigation_filters() {
        let (_d, mut app) = app();
        app.handle_key(key(KeyCode::Char('h')));
        assert_eq!(app.focus, Focus::Notebooks);
        app.handle_key(key(KeyCode::Down));
        assert_eq!(app.hits.len(), 1);
        assert_eq!(app.current().unwrap().title, "Groceries");
    }

    #[test]
    fn live_search_and_escape() {
        let (_d, mut app) = app();
        app.handle_key(key(KeyCode::Char('/')));
        type_str(&mut app, "eggs");
        assert_eq!(app.mode, Mode::Search);
        assert_eq!(app.hits.len(), 1);
        app.handle_key(key(KeyCode::Enter));
        assert_eq!(app.mode, Mode::Normal);
        assert_eq!(app.filter.query, "eggs");
        app.handle_key(key(KeyCode::Esc));
        assert_eq!(app.hits.len(), 3);
    }

    #[test]
    fn tag_picker_filters() {
        let (_d, mut app) = app();
        app.handle_key(key(KeyCode::Char('t')));
        assert_eq!(app.mode, Mode::TagPicker);
        assert_eq!(app.tags[0].0, "backend");
        app.handle_key(key(KeyCode::Enter));
        assert_eq!(app.filter.tag.as_deref(), Some("backend"));
        assert_eq!(app.hits.len(), 2);
        app.handle_key(key(KeyCode::Char('T')));
        assert_eq!(app.hits.len(), 3);
    }

    #[test]
    fn new_note_creates_file_and_requests_edit() {
        let (_d, mut app) = app();
        app.handle_key(key(KeyCode::Char('n')));
        type_str(&mut app, "Fresh thought");
        let action = app.handle_key(key(KeyCode::Enter));
        let Action::Edit(path) = action else {
            panic!("expected edit")
        };
        assert!(path.ends_with("fresh-thought.md"));
        assert_eq!(app.current().unwrap().title, "Fresh thought");
        assert_eq!(app.hits.len(), 4);
    }

    #[test]
    fn delete_needs_confirmation() {
        let (_d, mut app) = app();
        app.handle_key(key(KeyCode::Char('d')));
        app.handle_key(key(KeyCode::Char('n')));
        assert_eq!(app.notes.len(), 3);
        app.handle_key(key(KeyCode::Char('d')));
        app.handle_key(key(KeyCode::Char('y')));
        assert_eq!(app.notes.len(), 2);
        assert!(app.status.as_deref().unwrap().starts_with("Deleted"));
    }

    #[test]
    fn enter_edits_and_q_quits() {
        let (_d, mut app) = app();
        assert!(matches!(
            app.handle_key(key(KeyCode::Enter)),
            Action::Edit(_)
        ));
        assert_eq!(app.handle_key(key(KeyCode::Char('q'))), Action::Quit);
        let ctrl_c = KeyEvent::new(KeyCode::Char('c'), KeyModifiers::CONTROL);
        assert_eq!(app.handle_key(ctrl_c), Action::Quit);
    }

    #[test]
    fn selection_is_clamped() {
        let (_d, mut app) = app();
        app.handle_key(key(KeyCode::Char('G')));
        assert_eq!(app.selected, 2);
        app.handle_key(key(KeyCode::Down));
        assert_eq!(app.selected, 2);
        app.handle_key(key(KeyCode::Char('g')));
        assert_eq!(app.selected, 0);
    }
}
