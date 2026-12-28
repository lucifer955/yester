//! Reading and changing the Markdown of a day.
//!
//! Every `## ` heading starts an entry, except inside a code block.

use super::Entry;
use chrono::NaiveDate;

/// Follows code fences, so that `## ` inside a code block is just text.
#[derive(Default)]
struct Fence {
    /// The character and length of the fence that is open.
    open: Option<(char, usize)>,
}

impl Fence {
    /// Take the next line. Returns whether it is part of a code block.
    fn covers(&mut self, line: &str) -> bool {
        let text = line.trim_start();
        let run = |c: char| text.chars().take_while(|&found| found == c).count();
        match self.open {
            Some((mark, length)) => {
                if run(mark) >= length && text.trim_end().chars().all(|c| c == mark) {
                    self.open = None;
                }
                true
            }
            None => {
                self.open = ['`', '~']
                    .into_iter()
                    .map(|c| (c, run(c)))
                    .find(|(_, length)| *length >= 3);
                self.open.is_some()
            }
        }
    }
}

/// The entries of a day. Text before the first entry is ignored.
pub fn parse_day(day: &str) -> Vec<Entry> {
    let mut entries: Vec<Entry> = Vec::new();
    let mut fence = Fence::default();
    for (index, line) in day.lines().enumerate() {
        let in_code = fence.covers(line);
        match line.strip_prefix("## ") {
            Some(heading) if !in_code => entries.push(Entry::parse_heading(heading, index)),
            _ => {
                if let Some(entry) = entries.last_mut() {
                    entry.body.push_str(line);
                    entry.body.push('\n');
                }
            }
        }
    }
    for entry in &mut entries {
        entry.body = entry.body.trim().to_string();
    }
    entries
}

/// Make text safe to use as the body of an entry. Large headings would start
/// a new entry, and an open code block would swallow the entries after it.
pub fn embed(text: &str) -> String {
    let mut fence = Fence::default();
    let mut lines: Vec<String> = Vec::new();
    for line in text.trim().lines() {
        let is_large_heading = line.starts_with("# ") || line.starts_with("## ");
        if !fence.covers(line) && is_large_heading {
            lines.push(format!("### {}", line.trim_start_matches('#').trim_start()));
        } else {
            lines.push(line.to_string());
        }
    }
    if let Some((mark, length)) = fence.open {
        lines.push(mark.to_string().repeat(length));
    }
    lines.join("\n")
}

/// Change `[todo]` to `[done:DATE]` in the heading at `line`. Everything else
/// stays exactly as it was.
pub fn mark_done(day: &str, line: usize, on: NaiveDate) -> Option<String> {
    const TODO: &str = "[todo]";
    let mut lines: Vec<&str> = day.split_inclusive('\n').collect();
    let heading = *lines.get(line)?;
    let at = heading.to_ascii_lowercase().find(TODO)?;
    let heading = format!(
        "{}[done:{on}]{}",
        &heading[..at],
        &heading[at + TODO.len()..]
    );
    lines[line] = &heading;
    Some(lines.concat())
}

#[cfg(test)]
mod tests {
    use super::super::Kind;
    use super::*;

    const DAY: &str = "# 2026-12-15 Tuesday

## 09:14 #work #azure

Investigated retry behaviour.
Second line.

## 10:02 [todo] @home

Call the dentist.

## Hand-written heading

```
## not a heading
```
";

    #[test]
    fn parses_entries() {
        let entries = parse_day(DAY);
        assert_eq!(entries.len(), 3);
        assert_eq!(entries[0].time.as_deref(), Some("09:14"));
        assert_eq!(entries[0].tags, ["work", "azure"]);
        assert_eq!(
            entries[0].body,
            "Investigated retry behaviour.\nSecond line."
        );
        assert_eq!(entries[1].kind, Kind::Todo);
        assert_eq!(entries[1].project.as_deref(), Some("home"));
        assert_eq!(entries[2].title, "Hand-written heading");
        assert!(entries[2].body.contains("## not a heading"));
    }

    #[test]
    fn pasted_markdown_stays_one_entry() {
        let pasted = "Meeting\n\n## Actions\n- call Sam\n\n~~~~\n## code\n~~~\nstill code";
        let day = [
            Entry::new(Kind::Note, pasted).render(),
            Entry::new(Kind::Todo, "next").render(),
        ]
        .join("\n");
        let entries = parse_day(&day);
        assert_eq!(entries.len(), 2, "{day}");
        assert!(entries[0].body.contains("### Actions"), "{day}");
        assert!(entries[0].body.contains("\n## code\n"), "{day}");
        assert_eq!(entries[1].body, "next");
    }

    #[test]
    fn marks_a_todo_done_and_nothing_else() {
        let on = "2026-12-16".parse().unwrap();
        let line = parse_day(DAY)[1].line;
        let done = mark_done(DAY, line, on).unwrap();
        assert_eq!(done, DAY.replace("[todo]", "[done:2026-12-16]"));
        assert_eq!(mark_done(&done, line, on), None);
        assert_eq!(mark_done(DAY, 999, on), None);

        // Windows line endings survive.
        let windows = DAY.replace('\n', "\r\n");
        let done = mark_done(&windows, line, on).unwrap();
        assert_eq!(done, windows.replace("[todo]", "[done:2026-12-16]"));
    }
}
