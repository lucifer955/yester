//! The notes on disk: one Markdown file per day at `YYYY/MM/YYYY-MM-DD.md`.
//!
//! yester only ever appends entries and marks todos as done, so anything you
//! edit by hand is kept.

mod entry;
mod markdown;

pub use entry::{Entry, Kind, clean_label};

use anyhow::{Context, Result};
use chrono::NaiveDate;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use walkdir::WalkDir;

pub struct Journal {
    root: PathBuf,
}

/// An entry together with where it lives.
#[derive(Debug, Clone)]
pub struct Note {
    pub date: NaiveDate,
    /// Position in its day, counted from 1.
    pub number: usize,
    pub entry: Entry,
}

impl Note {
    /// A name for this note that doesn't change when others are added.
    pub fn id(&self) -> String {
        format!("{}:{}", self.date, self.number)
    }
}

impl Journal {
    pub fn new(root: PathBuf) -> Self {
        Journal { root }
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    fn day_path(&self, date: NaiveDate) -> PathBuf {
        self.root.join(date.format("%Y/%m/%Y-%m-%d.md").to_string())
    }

    /// The Markdown of one day, or `None` when nothing was written.
    pub fn read_day(&self, date: NaiveDate) -> Result<Option<String>> {
        let path = self.day_path(date);
        if !path.exists() {
            return Ok(None);
        }
        read(&path).map(Some)
    }

    /// The file of one day, created with its header if needed.
    pub fn ensure_day(&self, date: NaiveDate) -> Result<PathBuf> {
        let path = self.day_path(date);
        if !path.exists() {
            if let Some(parent) = path.parent() {
                fs::create_dir_all(parent)
                    .with_context(|| format!("could not create {}", parent.display()))?;
            }
            write(&path, &format!("# {}\n", date.format("%Y-%m-%d %A")))?;
        }
        Ok(path)
    }

    pub fn append(&self, date: NaiveDate, entry: &Entry) -> Result<()> {
        let path = self.ensure_day(date)?;
        let day = read(&path)?;
        let gap = if day.ends_with("\n\n") {
            ""
        } else if day.ends_with('\n') {
            "\n"
        } else {
            "\n\n"
        };
        // Really append, so that a crash can't damage earlier notes.
        OpenOptions::new()
            .append(true)
            .open(&path)
            .and_then(|mut file| file.write_all(format!("{gap}{}", entry.render()).as_bytes()))
            .with_context(|| format!("could not write {}", path.display()))
    }

    /// Every day that has a file, oldest first.
    pub fn days(&self) -> Vec<NaiveDate> {
        let mut days: Vec<NaiveDate> = WalkDir::new(&self.root)
            .into_iter()
            .filter_entry(|e| e.depth() == 0 || !e.file_name().to_string_lossy().starts_with('.'))
            .filter_map(Result::ok)
            .filter_map(|e| e.file_name().to_str()?.strip_suffix(".md")?.parse().ok())
            // Ignore copies elsewhere: a day has exactly one place.
            .filter(|date| self.day_path(*date).is_file())
            .collect();
        days.sort();
        days.dedup();
        days
    }

    /// Whether this folder is for notes, or could become it: it has day files,
    /// or nothing except what GitHub puts in a new repo.
    pub fn is_for_notes(&self) -> Result<bool> {
        const STARTER_FILES: [&str; 5] =
            [".git", ".gitattributes", ".gitignore", "README", "LICENSE"];
        if !self.days().is_empty() {
            return Ok(true);
        }
        for file in fs::read_dir(&self.root)? {
            let name = file?.file_name();
            let name = name.to_string_lossy();
            let stem = name.strip_suffix(".md").unwrap_or(&name);
            if !STARTER_FILES.contains(&stem) {
                return Ok(false);
            }
        }
        Ok(true)
    }

    pub fn notes_on(&self, date: NaiveDate) -> Result<Vec<Note>> {
        let day = self.read_day(date)?.unwrap_or_default();
        let entries = markdown::parse_day(&day).into_iter().enumerate();
        Ok(entries
            .map(|(index, entry)| Note {
                date,
                number: index + 1,
                entry,
            })
            .collect())
    }

    /// Every note, oldest first.
    pub fn notes(&self) -> Result<Vec<Note>> {
        let mut notes = Vec::new();
        for date in self.days() {
            notes.extend(self.notes_on(date)?);
        }
        Ok(notes)
    }

    pub fn open_todos(&self) -> Result<Vec<Note>> {
        let mut notes = self.notes()?;
        notes.retain(|note| note.entry.kind == Kind::Todo);
        Ok(notes)
    }

    /// Mark a todo as done on the day `on`.
    pub fn finish(&self, todo: &Note, on: NaiveDate) -> Result<()> {
        let path = self.day_path(todo.date);
        let day = markdown::mark_done(&read(&path)?, todo.entry.line, on)
            .with_context(|| format!("{} is not an open todo", todo.id()))?;
        write(&path, &day)
    }
}

fn read(path: &Path) -> Result<String> {
    fs::read_to_string(path).with_context(|| format!("could not read {}", path.display()))
}

fn write(path: &Path, text: &str) -> Result<()> {
    fs::write(path, text).with_context(|| format!("could not write {}", path.display()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn appends_finds_and_finishes() {
        let temp = tempfile::TempDir::new().unwrap();
        let journal = Journal::new(temp.path().to_path_buf());
        let day: NaiveDate = "2026-12-15".parse().unwrap();

        journal.append(day, &Entry::new(Kind::Note, "one")).unwrap();
        journal.append(day, &Entry::new(Kind::Todo, "two")).unwrap();
        fs::write(temp.path().join("2026-01-01.md"), "## stray copy\n").unwrap();

        assert_eq!(
            fs::read_to_string(temp.path().join("2026/12/2026-12-15.md")).unwrap(),
            "# 2026-12-15 Tuesday\n\n## Note\n\none\n\n## [todo]\n\ntwo\n"
        );
        assert_eq!(journal.days(), [day]);

        let todos = journal.open_todos().unwrap();
        assert_eq!(todos[0].id(), "2026-12-15:2");
        journal.finish(&todos[0], day).unwrap();
        assert!(journal.open_todos().unwrap().is_empty());
        assert!(journal.finish(&todos[0], day).is_err());
        assert_eq!(journal.notes().unwrap()[1].entry.done_on, Some(day));
    }
}
