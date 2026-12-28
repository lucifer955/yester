//! Looking at notes: home, show, edit, list, search and export.

use super::App;
use super::view::{self, BOLD, DIM};
use crate::cli::{Filter, Period};
use crate::journal::{Kind, Note};
use crate::{dates, editor, git};
use anyhow::Result;
use chrono::NaiveDate;
use std::io::Write;

/// Plain `yester`: where you are today, or how to start.
pub fn home(app: &mut App) -> Result<()> {
    if !app.config.is_set_up() {
        writeln!(
            app.out,
            "Welcome to yester, a work log for developers.\n\n\
             Run `yester setup` to choose where your notes live. It takes a minute.\n\
             Run `yester help` to see everything it can do."
        )?;
        return Ok(());
    }
    let today = app.today;
    show_day(app, today)?;
    let open = app.journal()?.open_todos()?.len();
    if open > 0 {
        let todos = if open == 1 { "todo" } else { "todos" };
        writeln!(app.out, "\n{DIM}{open} open {todos}: yester todo{DIM:#}")?;
    }
    Ok(())
}

pub fn show(app: &mut App, date: &str, raw: bool) -> Result<()> {
    let date = dates::parse(date, app.today)?;
    if !raw {
        return show_day(app, date);
    }
    if let Some(day) = app.journal()?.read_day(date)? {
        write!(app.out, "{day}")?;
    }
    Ok(())
}

fn show_day(app: &mut App, date: NaiveDate) -> Result<()> {
    let notes = app.journal()?.notes_on(date)?;
    writeln!(app.out, "{BOLD}{}{BOLD:#}", date.format("%A %-d %B %Y"))?;
    if notes.is_empty() {
        writeln!(app.out, "\nNothing written.")?;
    }
    for Note { entry, .. } in &notes {
        writeln!(app.out, "\n{}", view::heading(entry))?;
        for line in entry.body.lines() {
            writeln!(app.out, "  {line}")?;
        }
    }
    Ok(())
}

pub fn edit(app: &mut App, date: &str) -> Result<()> {
    let date = dates::parse(date, app.today)?;
    let journal = app.journal()?;
    editor::open(&app.config, &journal.ensure_day(date)?)?;
    let _lock = git::lock(journal.root())?;
    app.save(&journal, &format!("edit: {date}"))
}

pub fn list(app: &mut App, period: &Period, filter: &Filter, kind: Option<Kind>) -> Result<()> {
    let days = period.start(app.today)..=app.today;
    print_matching(app, |Note { date, entry, .. }| {
        days.contains(date)
            && filter.tag.iter().all(|tag| entry.has_tag(tag))
            && filter.project.iter().all(|name| entry.in_project(name))
            && kind.is_none_or(|kind| kind == entry.kind)
    })
}

pub fn search(app: &mut App, words: &str) -> Result<()> {
    let words = words.to_lowercase();
    print_matching(app, |Note { entry, .. }| {
        let text = format!(
            "{}\n{}\n{}",
            entry.title,
            entry.body,
            entry.labels().join(" ")
        );
        text.to_lowercase().contains(&words)
    })
}

fn print_matching(app: &mut App, wanted: impl Fn(&Note) -> bool) -> Result<()> {
    let mut notes = app.journal()?.notes()?;
    notes.retain(wanted);
    if notes.is_empty() {
        writeln!(app.out, "No notes found.")?;
    }
    for Note { date, entry, .. } in &notes {
        writeln!(app.out, "{DIM}{date}{DIM:#} {}", view::list_line(entry))?;
    }
    Ok(())
}

pub fn export(app: &mut App, period: &Period) -> Result<()> {
    let journal = app.journal()?;
    let days = period.start(app.today)..=app.today;
    let mut documents = Vec::new();
    for date in journal
        .days()
        .into_iter()
        .filter(|date| days.contains(date))
    {
        documents.extend(journal.read_day(date)?);
    }
    if documents.is_empty() {
        anstream::eprintln!("No notes found.");
    }
    let documents: Vec<&str> = documents.iter().map(|day| day.trim_end()).collect();
    for (index, day) in documents.iter().enumerate() {
        let gap = if index == 0 { "" } else { "\n" };
        writeln!(app.out, "{gap}{day}")?;
    }
    Ok(())
}
