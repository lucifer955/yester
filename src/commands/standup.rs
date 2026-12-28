//! `yester standup`: what you did since you last worked, and what is still open.

use super::view::BOLD;
use super::{App, todo};
use crate::cli::StandupArgs;
use crate::dates;
use crate::journal::{Kind, Note};
use crate::project::{self, Commit};
use anyhow::Result;
use chrono::{Days, NaiveDate};
use std::collections::BTreeMap;
use std::io::Write;

pub fn run(app: &mut App, args: StandupArgs) -> Result<()> {
    let journal = app.journal()?;
    let notes = journal.notes()?;
    let since = match &args.since {
        Some(date) => dates::parse(date, app.today)?,
        None => last_day_worked(&notes, app.today),
    };

    let mut log = Log::default();
    for note in &notes {
        log.add_note(note, args.project.as_deref());
    }
    let project = project::current(journal.root());
    if let Some(project) = project.filter(|_| !args.no_commits) {
        // Commits of this repo don't belong in the standup of another project.
        let wanted = args.project.as_ref();
        if wanted.is_none_or(|name| {
            name.trim_start_matches('@')
                .eq_ignore_ascii_case(&project.name)
        }) {
            for commit in project.my_commits(since) {
                log.add_commit(&commit, &project.name);
            }
        }
    }

    let mut empty = true;
    for (date, items) in log.days.range(since..=app.today) {
        writeln!(
            app.out,
            "{BOLD}{}{BOLD:#}",
            dates::friendly(*date, app.today)
        )?;
        for item in items {
            writeln!(app.out, "  - {item}")?;
        }
        writeln!(app.out)?;
        empty = false;
    }
    if empty {
        writeln!(app.out, "Nothing logged since {since}.\n")?;
    }

    // Keep the numbers of `yester todo`, so `yester done 2` works from here too.
    let open = notes.iter().filter(|note| note.entry.kind == Kind::Todo);
    let open: Vec<(usize, &Note)> = (1..)
        .zip(open)
        .filter(|(_, todo)| args.project.iter().all(|p| todo.entry.in_project(p)))
        .collect();
    if open.is_empty() {
        writeln!(app.out, "No open todos.")?;
    } else {
        writeln!(app.out, "{BOLD}Open todos{BOLD:#}")?;
    }
    for (number, note) in open {
        writeln!(app.out, "{}", todo::line(number, note))?;
    }
    Ok(())
}

/// What was done on each day, one line per item.
#[derive(Default)]
struct Log {
    days: BTreeMap<NaiveDate, Vec<String>>,
}

impl Log {
    fn add_note(&mut self, note: &Note, project: Option<&str>) {
        let entry = &note.entry;
        let prefix = match entry.kind {
            Kind::Todo => return,
            Kind::Note => "",
            Kind::Done => "Finished: ",
            Kind::Idea => "Idea: ",
            Kind::Til => "Learned: ",
            Kind::Decision => "Decided: ",
        };
        if project.is_some_and(|name| !entry.in_project(name)) {
            return;
        }
        let project = entry.project.iter().map(|name| format!(" ({name})"));
        let item = format!("{prefix}{}{}", entry.summary(), project.collect::<String>());
        self.days.entry(day_of(note)).or_default().push(item);
    }

    fn add_commit(&mut self, commit: &Commit, project: &str) {
        let item = format!("{} ({project} {})", commit.subject, commit.hash);
        self.days.entry(commit.date).or_default().push(item);
    }
}

/// The day a note counts for. A todo counts when it is finished.
fn day_of(note: &Note) -> NaiveDate {
    note.entry.done_on.unwrap_or(note.date)
}

/// The latest day before today with something on it, so that Monday's
/// standup covers Friday. Without one, yesterday.
fn last_day_worked(notes: &[Note], today: NaiveDate) -> NaiveDate {
    notes
        .iter()
        .filter(|note| note.entry.kind != Kind::Todo)
        .map(day_of)
        .filter(|day| *day < today)
        .max()
        .unwrap_or(today - Days::new(1))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::journal::Entry;

    fn date(text: &str) -> NaiveDate {
        text.parse().unwrap()
    }

    fn note(day: &str, kind: Kind, text: &str) -> Note {
        Note {
            date: date(day),
            number: 1,
            entry: Entry::new(kind, text),
        }
    }

    #[test]
    fn monday_covers_friday() {
        let monday = date("2026-12-14");
        let mut notes = vec![
            note("2026-12-10", Kind::Note, "thursday"),
            note("2026-12-11", Kind::Note, "friday"),
            note("2026-12-13", Kind::Todo, "written on sunday, not work yet"),
            note("2026-12-14", Kind::Note, "monday"),
        ];
        assert_eq!(last_day_worked(&notes, monday), date("2026-12-11"));
        assert_eq!(last_day_worked(&[], monday), date("2026-12-13"));

        // Finishing an old todo on Saturday counts as work on Saturday.
        notes[0].entry.kind = Kind::Done;
        notes[0].entry.done_on = Some(date("2026-12-12"));
        assert_eq!(last_day_worked(&notes, monday), date("2026-12-12"));
    }

    #[test]
    fn log_describes_and_filters() {
        let mut decision = note("2026-12-11", Kind::Decision, "use SQLite");
        decision.entry.project = Some("api".to_string());
        let other = note("2026-12-11", Kind::Note, "lunch");

        let mut log = Log::default();
        log.add_note(&decision, Some("API"));
        log.add_note(&other, Some("api"));
        log.add_commit(
            &Commit {
                date: date("2026-12-11"),
                hash: "a1b2c3d".to_string(),
                subject: "Add migrations".to_string(),
            },
            "api",
        );
        assert_eq!(
            log.days[&date("2026-12-11")],
            ["Decided: use SQLite (api)", "Add migrations (api a1b2c3d)"]
        );
    }
}
