//! `yester todo` and `yester done`

use super::view::{self, DIM};
use super::{App, add};
use crate::cli::{Labels, TodoArgs};
use crate::git;
use crate::journal::{Kind, Note};
use anyhow::{Result, bail};
use std::io::Write;

pub fn add(app: &mut App, args: TodoArgs) -> Result<()> {
    let text = args.text.join(" ");
    if text.trim().is_empty() {
        bail!("the todo is empty, so nothing was saved");
    }
    add::write(app, app.today, Kind::Todo, args.labels, &text)
}

pub fn list(app: &mut App, only: Labels) -> Result<()> {
    let todos = app.journal()?.open_todos()?;
    let mut found = false;
    // Number before filtering, so that `yester done 3` always means the same.
    for (number, todo) in (1..).zip(&todos) {
        let entry = &todo.entry;
        let wanted = only.tags.iter().all(|tag| entry.has_tag(tag))
            && only.project.iter().all(|name| entry.in_project(name));
        if wanted {
            writeln!(app.out, "{}", line(number, todo))?;
            found = true;
        }
    }
    if !found {
        writeln!(app.out, "No open todos.")?;
    }
    Ok(())
}

pub fn done(app: &mut App, which: &[String]) -> Result<()> {
    let journal = app.journal()?;
    let _lock = git::lock(journal.root())?;
    let todos = journal.open_todos()?;
    let finished = pick(&todos, which)?;
    for todo in &finished {
        journal.finish(todo, app.today)?;
        writeln!(app.out, "Done: {}", view::one_line(&todo.entry))?;
    }
    let names: Vec<String> = finished.iter().map(|todo| todo.entry.summary()).collect();
    app.save(&journal, &format!("done: {}", names.join(", ")))
}

/// `  3  text @project #tag  2026-12-15`
pub fn line(number: usize, todo: &Note) -> String {
    let text = view::one_line(&todo.entry);
    format!("{number:>3}  {text}  {DIM}{}{DIM:#}", todo.date)
}

/// Find the todos meant by numbers, IDs (`2026-12-15:2`) or words.
fn pick<'a>(todos: &'a [Note], which: &[String]) -> Result<Vec<&'a Note>> {
    let by_number = |word: &String| {
        if let Ok(number) = word.parse::<usize>() {
            return Some((word.clone(), todos.get(number.wrapping_sub(1))));
        }
        let (date, number) = word.split_once(':')?;
        date.parse::<chrono::NaiveDate>().ok()?;
        number.parse::<usize>().ok()?;
        Some((word.clone(), todos.iter().find(|todo| todo.id() == *word)))
    };
    if let Some(numbers) = which.iter().map(by_number).collect::<Option<Vec<_>>>() {
        let mut picked: Vec<&Note> = Vec::new();
        for (name, todo) in numbers {
            let Some(todo) = todo else {
                bail!("there is no open todo {name}. Run `yester todo` to see them.");
            };
            if !picked.iter().any(|other| other.id() == todo.id()) {
                picked.push(todo);
            }
        }
        return Ok(picked);
    }

    let words = which.join(" ").to_lowercase();
    let matches: Vec<(usize, &Note)> = (1..)
        .zip(todos)
        .filter(|(_, todo)| todo.entry.summary().to_lowercase().contains(&words))
        .collect();
    match matches.as_slice() {
        [] => bail!("no open todo contains '{words}'. Run `yester todo` to see them."),
        [(_, todo)] => Ok(vec![todo]),
        several => {
            let lines: Vec<String> = several.iter().map(|(n, todo)| line(*n, todo)).collect();
            bail!(
                "'{words}' matches {} todos. Use a number:\n{}",
                several.len(),
                lines.join("\n")
            )
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::journal::Entry;

    fn picked(which: &[&str]) -> Result<Vec<usize>, String> {
        let todos: Vec<Note> = (1..)
            .zip(["Renew passport", "Review billing PR", "Pay billing invoice"])
            .map(|(number, text)| Note {
                date: "2026-12-15".parse().unwrap(),
                number: number * 2,
                entry: Entry::new(Kind::Todo, text),
            })
            .collect();
        let which: Vec<String> = which.iter().map(|word| word.to_string()).collect();
        pick(&todos, &which)
            .map(|notes| notes.iter().map(|note| note.number / 2).collect())
            .map_err(|err| err.to_string())
    }

    #[test]
    fn picks_by_number_id_or_words() {
        assert_eq!(picked(&["1", "3", "1"]).unwrap(), [1, 3]);
        assert_eq!(picked(&["2026-12-15:4"]).unwrap(), [2]);
        assert_eq!(picked(&["PASSPORT"]).unwrap(), [1]);
        assert_eq!(picked(&["billing", "pr"]).unwrap(), [2]);
    }

    #[test]
    fn explains_what_it_cannot_pick() {
        assert!(picked(&["0"]).unwrap_err().contains("no open todo 0"));
        assert!(picked(&["1", "9"]).unwrap_err().contains("no open todo 9"));
        assert!(picked(&["dentist"]).unwrap_err().contains("'dentist'"));
        let several = picked(&["billing"]).unwrap_err();
        assert!(several.contains("2 todos") && several.contains("Pay billing"));
    }
}
