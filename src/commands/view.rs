//! How notes look in the terminal.

use crate::journal::{Entry, Kind};
use anstyle::{AnsiColor, Style};

pub const BOLD: Style = Style::new().bold();
pub const DIM: Style = Style::new().dimmed();
const LABEL: Style = AnsiColor::Cyan.on_default();

/// `text @project #tag`, on one line.
pub fn one_line(entry: &Entry) -> String {
    join([entry.summary(), labels(entry)])
}

/// `09:14 [idea] text @project #tag`
pub fn list_line(entry: &Entry) -> String {
    join([time(entry), marker(entry), one_line(entry)])
}

/// `09:14 [idea] title @project #tag`, to go above the full text.
pub fn heading(entry: &Entry) -> String {
    let title = format!("{BOLD}{}{BOLD:#}", entry.title);
    let title = if entry.title.is_empty() {
        String::new()
    } else {
        title
    };
    join([time(entry), marker(entry), title, labels(entry)])
}

fn time(entry: &Entry) -> String {
    let time = entry.time.as_deref().unwrap_or("--:--");
    format!("{DIM}{time}{DIM:#}")
}

fn marker(entry: &Entry) -> String {
    let color = match entry.kind {
        Kind::Note => return String::new(),
        Kind::Todo => AnsiColor::Yellow,
        Kind::Done => AnsiColor::Green,
        Kind::Idea | Kind::Til | Kind::Decision => AnsiColor::Magenta,
    };
    let style = color.on_default();
    let marker = entry.kind.marker().unwrap_or_default();
    format!("{style}[{marker}]{style:#}")
}

fn labels(entry: &Entry) -> String {
    let labels = entry.labels();
    if labels.is_empty() {
        return String::new();
    }
    format!("{LABEL}{}{LABEL:#}", labels.join(" "))
}

fn join<const N: usize>(parts: [String; N]) -> String {
    let parts: Vec<String> = parts.into_iter().filter(|part| !part.is_empty()).collect();
    parts.join(" ")
}
