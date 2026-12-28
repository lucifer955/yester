//! One note, and the heading line that describes it.
//!
//! ```markdown
//! ## 09:14 [todo] @api #billing
//! ```

use super::markdown;
use chrono::NaiveDate;

#[derive(Debug, Clone, Copy, PartialEq, Eq, clap::ValueEnum)]
pub enum Kind {
    Note,
    Todo,
    Done,
    Idea,
    Til,
    Decision,
}

impl Kind {
    /// The word between brackets in a heading. Plain notes have none.
    pub fn marker(self) -> Option<&'static str> {
        match self {
            Kind::Note => None,
            Kind::Todo => Some("todo"),
            Kind::Done => Some("done"),
            Kind::Idea => Some("idea"),
            Kind::Til => Some("til"),
            Kind::Decision => Some("decision"),
        }
    }

    fn from_marker(marker: &str) -> Option<Kind> {
        [
            Kind::Todo,
            Kind::Done,
            Kind::Idea,
            Kind::Til,
            Kind::Decision,
        ]
        .into_iter()
        .find(|kind| {
            kind.marker()
                .is_some_and(|m| m.eq_ignore_ascii_case(marker))
        })
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Entry {
    /// `HH:MM`
    pub time: Option<String>,
    pub kind: Kind,
    /// When a todo was finished. Notes from before v0.4 don't have it.
    pub done_on: Option<NaiveDate>,
    pub project: Option<String>,
    pub tags: Vec<String>,
    /// Any other words in the heading, from notes written by hand.
    pub title: String,
    pub body: String,
    /// Line of the heading in its day file, counted from 0.
    pub line: usize,
}

impl Entry {
    pub fn new(kind: Kind, body: &str) -> Self {
        Entry {
            time: None,
            kind,
            done_on: None,
            project: None,
            tags: Vec::new(),
            title: String::new(),
            body: body.to_string(),
            line: 0,
        }
    }

    /// The entry as Markdown.
    pub fn render(&self) -> String {
        let mut words: Vec<String> = self.time.iter().cloned().collect();
        words.extend(self.kind.marker().map(|marker| format!("[{marker}]")));
        words.extend(self.labels());
        if words.is_empty() {
            words.push("Note".to_string());
        }
        let body = markdown::embed(&self.body);
        format!("## {}\n\n{body}\n", words.join(" "))
    }

    /// Read the text after `## `.
    pub fn parse_heading(heading: &str, line: usize) -> Self {
        let mut entry = Entry::new(Kind::Note, "");
        entry.line = line;
        let mut title = Vec::new();
        for (index, word) in heading.split_whitespace().enumerate() {
            let label = |prefix| word.strip_prefix(prefix).filter(|name| !name.is_empty());
            if index == 0 && is_time(word) {
                entry.time = Some(word.to_string());
            } else if let (Kind::Note, Some((kind, done_on))) = (entry.kind, parse_marker(word)) {
                entry.kind = kind;
                entry.done_on = done_on;
            } else if let Some(tag) = label('#') {
                entry.tags.push(tag.to_string());
            } else if let (true, None, Some(project)) =
                (title.is_empty(), &entry.project, label('@'))
            {
                entry.project = Some(project.to_string());
            } else {
                title.push(word);
            }
        }
        // `render` writes "Note" when there is nothing else to say.
        if title != ["Note"] {
            entry.title = title.join(" ");
        }
        entry
    }

    /// Title and body on one line.
    pub fn summary(&self) -> String {
        let words = self.title.split_whitespace();
        let words: Vec<&str> = words.chain(self.body.split_whitespace()).collect();
        words.join(" ")
    }

    /// `@project` and `#tags`, as shown in headings and lists.
    pub fn labels(&self) -> Vec<String> {
        let project = self.project.iter().map(|name| format!("@{name}"));
        let tags = self.tags.iter().map(|tag| format!("#{tag}"));
        project.chain(tags).collect()
    }

    pub fn has_tag(&self, tag: &str) -> bool {
        let tag = clean_label(tag, '#');
        self.tags.iter().any(|t| t.eq_ignore_ascii_case(&tag))
    }

    pub fn in_project(&self, project: &str) -> bool {
        let project = clean_label(project, '@');
        self.project
            .as_ref()
            .is_some_and(|p| p.eq_ignore_ascii_case(&project))
    }
}

/// Turn what someone typed into a single word that fits in a heading.
pub fn clean_label(label: &str, prefix: char) -> String {
    let label = label.trim().trim_start_matches(prefix);
    label.split_whitespace().collect::<Vec<_>>().join("-")
}

/// `[todo]`, or `[done:2026-12-15]` with the day it was finished.
fn parse_marker(word: &str) -> Option<(Kind, Option<NaiveDate>)> {
    let marker = word.strip_prefix('[')?.strip_suffix(']')?;
    match marker.split_once(':') {
        Some((kind, date)) => {
            let kind = Kind::from_marker(kind).filter(|kind| *kind == Kind::Done)?;
            Some((kind, Some(date.parse().ok()?)))
        }
        None => Some((Kind::from_marker(marker)?, None)),
    }
}

fn is_time(word: &str) -> bool {
    let is_number = |s: &str| s.len() == 2 && s.bytes().all(|b| b.is_ascii_digit());
    word.split_once(':')
        .is_some_and(|(hours, minutes)| is_number(hours) && is_number(minutes))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn heading_round_trips() {
        let entry = Entry {
            time: Some("08:00".to_string()),
            project: Some("api".to_string()),
            tags: vec!["side-project".to_string()],
            ..Entry::new(Kind::Idea, "Build a thing")
        };
        let text = entry.render();
        assert_eq!(
            text,
            "## 08:00 [idea] @api #side-project\n\nBuild a thing\n"
        );
        assert_eq!(markdown::parse_day(&text), [entry]);
    }

    #[test]
    fn reads_headings_written_by_hand() {
        let entry = Entry::parse_heading("Call with @sam about C# #work", 0);
        assert_eq!(entry.title, "Call with @sam about C#");
        assert_eq!(entry.project, None);
        assert_eq!(entry.tags, ["work"]);

        let entry = Entry::parse_heading("9:30 [TODO] [draft]", 0);
        assert_eq!(entry.kind, Kind::Todo);
        assert_eq!(entry.title, "9:30 [draft]");
    }

    #[test]
    fn an_empty_heading_reads_back_empty() {
        let entry = Entry::new(Kind::Note, "text");
        assert_eq!(markdown::parse_day(&entry.render()), [entry]);
    }

    #[test]
    fn reads_done_dates() {
        let done = Entry::parse_heading("10:02 [done:2026-12-15] #home", 0);
        assert_eq!(done.kind, Kind::Done);
        assert_eq!(done.done_on, "2026-12-15".parse().ok());
        assert_eq!(Entry::parse_heading("[done]", 0).done_on, None);
        assert_eq!(
            Entry::parse_heading("[todo:2026-12-15]", 0).kind,
            Kind::Note
        );
    }

    #[test]
    fn cleans_labels() {
        assert_eq!(clean_label(" #side  project ", '#'), "side-project");
        assert_eq!(clean_label("@api", '@'), "api");
        assert_eq!(clean_label("#", '#'), "");
    }
}
