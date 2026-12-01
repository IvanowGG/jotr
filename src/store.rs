//! The notes directory: notebooks are sub-folders, notes are `.md` files.

use crate::note::{self, Note, normalize_tag, slugify};
use anyhow::{Context, Result};
use chrono::{DateTime, Local};
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use thiserror::Error;

/// Notes placed directly in the root folder belong to this notebook.
pub const DEFAULT_NOTEBOOK: &str = "inbox";
/// Notebook for `jotr daily`.
pub const DAILY_NOTEBOOK: &str = "journal";

#[derive(Debug, Error, PartialEq)]
pub enum StoreError {
    #[error("no note matches '{0}'")]
    NotFound(String),
    #[error("'{query}' matches several notes: {}", candidates.join(", "))]
    Ambiguous {
        query: String,
        candidates: Vec<String>,
    },
    #[error("invalid notebook name '{0}' (use letters, digits, '-' or '_')")]
    InvalidNotebook(String),
}

#[derive(Debug, Clone)]
pub struct Store {
    root: PathBuf,
}

impl Store {
    pub fn new(root: impl Into<PathBuf>) -> Self {
        Self { root: root.into() }
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    /// Default location: `$JOTR_DIR` is handled by clap; otherwise `<data dir>/jotr`.
    pub fn default_root() -> PathBuf {
        dirs::data_dir()
            .or_else(dirs::home_dir)
            .unwrap_or_else(|| PathBuf::from("."))
            .join("jotr")
    }

    fn notebook_dir(&self, notebook: &str) -> PathBuf {
        if notebook == DEFAULT_NOTEBOOK {
            self.root.clone()
        } else {
            self.root.join(notebook)
        }
    }

    /// Loads every note, sorted by modification time (newest first).
    pub fn load(&self) -> Result<Vec<Note>> {
        let mut notes = Vec::new();
        if !self.root.exists() {
            return Ok(notes);
        }
        self.load_dir(&self.root, DEFAULT_NOTEBOOK, &mut notes)?;
        let mut dirs: Vec<_> = fs::read_dir(&self.root)
            .with_context(|| format!("cannot read {}", self.root.display()))?
            .filter_map(|e| e.ok())
            .filter(|e| e.file_type().map(|t| t.is_dir()).unwrap_or(false))
            .filter(|e| !e.file_name().to_string_lossy().starts_with('.'))
            .collect();
        dirs.sort_by_key(|e| e.file_name());
        for dir in dirs {
            let name = dir.file_name().to_string_lossy().into_owned();
            self.load_dir(&dir.path(), &name, &mut notes)?;
        }
        notes.sort_by(|a, b| b.modified.cmp(&a.modified).then_with(|| a.id.cmp(&b.id)));
        Ok(notes)
    }

    fn load_dir(&self, dir: &Path, notebook: &str, notes: &mut Vec<Note>) -> Result<()> {
        for entry in fs::read_dir(dir).with_context(|| format!("cannot read {}", dir.display()))? {
            let entry = entry?;
            let path = entry.path();
            if !entry.file_type()?.is_file() || path.extension().is_none_or(|e| e != "md") {
                continue;
            }
            let slug = path
                .file_stem()
                .map(|s| s.to_string_lossy().into_owned())
                .unwrap_or_default();
            let content = fs::read_to_string(&path)
                .with_context(|| format!("cannot read {}", path.display()))?;
            let mut note = Note::from_content(notebook, &slug, path.clone(), &content);
            note.modified = entry
                .metadata()
                .ok()
                .and_then(|m| m.modified().ok())
                .map(DateTime::<Local>::from);
            notes.push(note);
        }
        Ok(())
    }

    /// Notebook names with note counts (including empty notebook folders).
    pub fn notebooks(&self, notes: &[Note]) -> BTreeMap<String, usize> {
        let mut map = BTreeMap::new();
        if let Ok(entries) = fs::read_dir(&self.root) {
            for e in entries.flatten() {
                let name = e.file_name().to_string_lossy().into_owned();
                if e.file_type().map(|t| t.is_dir()).unwrap_or(false) && !name.starts_with('.') {
                    map.insert(name, 0);
                }
            }
        }
        for n in notes {
            *map.entry(n.notebook.clone()).or_insert(0) += 1;
        }
        map
    }

    pub fn validate_notebook(name: &str) -> Result<(), StoreError> {
        let ok = !name.is_empty()
            && name.len() <= 64
            && !name.starts_with('.')
            && name
                .chars()
                .all(|c| c.is_alphanumeric() || matches!(c, '-' | '_' | '.'));
        if ok {
            Ok(())
        } else {
            Err(StoreError::InvalidNotebook(name.to_string()))
        }
    }

    /// Creates a note file and returns it. The slug gets a numeric suffix if it is taken.
    pub fn create(&self, notebook: &str, title: &str, tags: &[String], body: &str) -> Result<Note> {
        Self::validate_notebook(notebook)?;
        let dir = self.notebook_dir(notebook);
        fs::create_dir_all(&dir).with_context(|| format!("cannot create {}", dir.display()))?;
        let base = slugify(title);
        let mut slug = base.clone();
        let mut n = 2;
        while dir.join(format!("{slug}.md")).exists() {
            slug = format!("{base}-{n}");
            n += 1;
        }
        let path = dir.join(format!("{slug}.md"));
        let tags: Vec<String> = tags
            .iter()
            .map(|t| normalize_tag(t))
            .filter(|t| !t.is_empty())
            .collect();
        let content = note::render(title, &tags, Local::now(), body);
        fs::write(&path, &content).with_context(|| format!("cannot write {}", path.display()))?;
        let mut note = Note::from_content(notebook, &slug, path, &content);
        note.modified = Some(Local::now());
        Ok(note)
    }

    /// Resolves a user query to exactly one note: exact id, exact slug, or a unique
    /// case-insensitive substring of id or title.
    pub fn find<'a>(&self, notes: &'a [Note], query: &str) -> Result<&'a Note, StoreError> {
        let q = query.trim().trim_end_matches(".md").to_lowercase();
        if let Some(n) = notes.iter().find(|n| n.id.to_lowercase() == q) {
            return Ok(n);
        }
        let by_slug: Vec<&Note> = notes
            .iter()
            .filter(|n| n.slug.to_lowercase() == q)
            .collect();
        if by_slug.len() == 1 {
            return Ok(by_slug[0]);
        }
        let candidates: Vec<&Note> = if by_slug.is_empty() {
            notes
                .iter()
                .filter(|n| n.id.to_lowercase().contains(&q) || n.title.to_lowercase().contains(&q))
                .collect()
        } else {
            by_slug
        };
        match candidates.len() {
            0 => Err(StoreError::NotFound(query.to_string())),
            1 => Ok(candidates[0]),
            _ => Err(StoreError::Ambiguous {
                query: query.to_string(),
                candidates: candidates.iter().map(|n| n.id.clone()).collect(),
            }),
        }
    }

    pub fn delete(&self, note: &Note) -> Result<()> {
        fs::remove_file(&note.path)
            .with_context(|| format!("cannot delete {}", note.path.display()))
    }

    /// Appends text to the end of a note, making sure it starts on a new line.
    pub fn append(&self, note: &Note, text: &str) -> Result<()> {
        use std::io::Write;
        let current = fs::read_to_string(&note.path)
            .with_context(|| format!("cannot read {}", note.path.display()))?;
        let mut f = fs::OpenOptions::new()
            .append(true)
            .open(&note.path)
            .with_context(|| format!("cannot open {}", note.path.display()))?;
        let sep = if current.is_empty() || current.ends_with('\n') {
            ""
        } else {
            "\n"
        };
        writeln!(f, "{sep}{}", text.trim_end())?;
        Ok(())
    }

    /// The daily note `journal/<date>.md`, created (tagged `journal`) when missing.
    pub fn daily(&self, date: chrono::NaiveDate) -> Result<Note> {
        let slug = date.format("%Y-%m-%d").to_string();
        let path = self.notebook_dir(DAILY_NOTEBOOK).join(format!("{slug}.md"));
        if path.exists() {
            let content = fs::read_to_string(&path)?;
            return Ok(Note::from_content(DAILY_NOTEBOOK, &slug, path, &content));
        }
        let title = date.format("%Y-%m-%d %A").to_string();
        let note = self.create(DAILY_NOTEBOOK, &title, &["journal".to_string()], "")?;
        // `create` slugifies the title; daily notes use the plain date as file name.
        let target = note.path.with_file_name(format!("{slug}.md"));
        fs::rename(&note.path, &target)?;
        let content = fs::read_to_string(&target)?;
        Ok(Note::from_content(DAILY_NOTEBOOK, &slug, target, &content))
    }

    /// Moves a note into another notebook, keeping its slug (suffixing on conflict).
    pub fn move_to(&self, note: &Note, notebook: &str) -> Result<PathBuf> {
        Self::validate_notebook(notebook)?;
        let dir = self.notebook_dir(notebook);
        fs::create_dir_all(&dir)?;
        let mut target = dir.join(format!("{}.md", note.slug));
        let mut n = 2;
        while target.exists() {
            target = dir.join(format!("{}-{n}.md", note.slug));
            n += 1;
        }
        fs::rename(&note.path, &target).with_context(|| {
            format!(
                "cannot move {} to {}",
                note.path.display(),
                target.display()
            )
        })?;
        Ok(target)
    }
}

/// Tag names with counts, sorted by name.
pub fn tag_counts(notes: &[Note]) -> BTreeMap<String, usize> {
    let mut map = BTreeMap::new();
    for n in notes {
        for t in &n.tags {
            *map.entry(t.clone()).or_insert(0) += 1;
        }
    }
    map
}

#[cfg(test)]
mod tests {
    use super::*;

    fn store() -> (tempfile::TempDir, Store) {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::new(dir.path());
        (dir, store)
    }

    #[test]
    fn create_and_load() {
        let (_d, s) = store();
        s.create(
            "work",
            "Meeting notes",
            &["#Work".into()],
            "Talked about #roadmap",
        )
        .unwrap();
        s.create("inbox", "Quick idea", &[], "").unwrap();
        let notes = s.load().unwrap();
        assert_eq!(notes.len(), 2);
        let m = notes.iter().find(|n| n.id == "work/meeting-notes").unwrap();
        assert_eq!(m.tags, vec!["roadmap", "work"]);
        assert!(s.root().join("quick-idea.md").exists());
        let books = s.notebooks(&notes);
        assert_eq!(books.get("inbox"), Some(&1));
        assert_eq!(books.get("work"), Some(&1));
        assert_eq!(tag_counts(&notes).get("work"), Some(&1));
    }

    #[test]
    fn duplicate_titles_get_suffixes() {
        let (_d, s) = store();
        let a = s.create("inbox", "Same", &[], "").unwrap();
        let b = s.create("inbox", "Same", &[], "").unwrap();
        assert_eq!(a.slug, "same");
        assert_eq!(b.slug, "same-2");
    }

    #[test]
    fn find_by_id_slug_and_substring() {
        let (_d, s) = store();
        s.create("work", "Weekly plan", &[], "").unwrap();
        s.create("home", "Weekly groceries", &[], "").unwrap();
        s.create("home", "Plants", &[], "").unwrap();
        let notes = s.load().unwrap();
        assert_eq!(
            s.find(&notes, "work/weekly-plan").unwrap().title,
            "Weekly plan"
        );
        assert_eq!(s.find(&notes, "plants.md").unwrap().title, "Plants");
        assert_eq!(s.find(&notes, "GROCER").unwrap().title, "Weekly groceries");
        assert!(matches!(
            s.find(&notes, "weekly"),
            Err(StoreError::Ambiguous { .. })
        ));
        assert_eq!(
            s.find(&notes, "zzz").unwrap_err(),
            StoreError::NotFound("zzz".into())
        );
    }

    #[test]
    fn delete_and_move() {
        let (_d, s) = store();
        let n = s.create("inbox", "Move me", &[], "").unwrap();
        let target = s.move_to(&n, "archive").unwrap();
        assert!(target.ends_with("archive/move-me.md"));
        let notes = s.load().unwrap();
        assert_eq!(notes[0].notebook, "archive");
        s.delete(&notes[0]).unwrap();
        assert!(s.load().unwrap().is_empty());
    }

    #[test]
    fn rejects_bad_notebooks() {
        let (_d, s) = store();
        assert!(s.create("../escape", "x", &[], "").is_err());
        assert!(s.create(".hidden", "x", &[], "").is_err());
        assert!(Store::validate_notebook("good_name-1").is_ok());
    }

    #[test]
    fn missing_root_is_empty() {
        let s = Store::new("definitely/missing/dir");
        assert!(s.load().unwrap().is_empty());
    }
}
