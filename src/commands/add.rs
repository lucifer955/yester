//! `yester add`

use super::App;
use super::view;
use crate::cli::{AddArgs, Labels};
use crate::journal::{Entry, Kind, clean_label};
use crate::{dates, editor, git};
use anyhow::{Context, Result, bail};
use chrono::{Local, NaiveDate};
use std::io::{IsTerminal, Read, Write};

pub fn run(app: &mut App, args: AddArgs) -> Result<()> {
    app.journal()?; // Fail before anyone writes a long note.
    let date = match &args.on {
        Some(date) => dates::parse(date, app.today)?,
        None => app.today,
    };
    let text = read_text(app, &args.text)?;
    write(app, date, args.kind, args.labels, &text)
}

/// Save a new entry and show what was saved.
pub fn write(app: &mut App, date: NaiveDate, kind: Kind, labels: Labels, text: &str) -> Result<()> {
    let journal = app.journal()?;
    let project = match labels.project {
        Some(project) => Some(project),
        None if labels.no_project => None,
        None => app.current_project(&journal),
    };
    let clean = |label: &String, prefix| Some(clean_label(label, prefix)).filter(|l| !l.is_empty());
    let entry = Entry {
        // The time of writing says nothing about another day.
        time: (date == app.today).then(|| Local::now().format("%H:%M").to_string()),
        done_on: (kind == Kind::Done).then_some(date),
        project: project.and_then(|name| clean(&name, '@')),
        tags: labels
            .tags
            .iter()
            .filter_map(|tag| clean(tag, '#'))
            .collect(),
        ..Entry::new(kind, text)
    };
    let _lock = git::lock(journal.root())?;
    journal.append(date, &entry)?;

    let what = kind.marker().unwrap_or("note");
    let first_line = text.lines().next().unwrap_or_default();
    writeln!(
        app.out,
        "Saved {what}{}: {}",
        if date == app.today {
            String::new()
        } else {
            format!(" on {date}")
        },
        view::one_line(&Entry {
            body: first_line.to_string(),
            ..entry
        })
    )?;
    app.save(&journal, &format!("{what}: {first_line}"))
}

fn read_text(app: &App, words: &[String]) -> Result<String> {
    let text = if !words.is_empty() {
        words.join(" ")
    } else if std::io::stdin().is_terminal() {
        editor::compose(&app.config)?
    } else {
        let mut piped = String::new();
        std::io::stdin()
            .read_to_string(&mut piped)
            .context("could not read the piped text")?;
        piped
    };
    let text = text.trim();
    if text.is_empty() {
        bail!("the note is empty, so nothing was saved");
    }
    Ok(text.to_string())
}
