//! The command line: every command, flag and help text.

use crate::journal::Kind;
use chrono::{Datelike, Duration, NaiveDate};
use clap::{Args, Parser, Subcommand};

const EXAMPLES: &str = "\
Examples:
  yester add fixed the login timeout      write a note
  yester todo review the billing PR       add a todo
  yester done billing                     finish it
  yester standup                          what to say this morning

Run `yester` on its own to see today.";

#[derive(Parser, Debug)]
#[command(name = "yester", version, about, after_help = EXAMPLES)]
pub struct Cli {
    #[command(subcommand)]
    pub command: Option<Command>,
}

#[derive(Subcommand, Debug)]
pub enum Command {
    /// Write a note (no text opens your editor; piped text works too)
    #[command(alias = "a")]
    Add(AddArgs),
    /// Add a todo, or list the open ones when no text is given
    #[command(alias = "todos")]
    Todo(TodoArgs),
    /// Finish a todo, by its number in `yester todo` or by words from its text
    Done {
        /// Numbers (`1 3`) or words (`billing`)
        #[arg(required = true)]
        which: Vec<String>,
    },
    /// What you did since you last worked, and what is still open
    Standup(StandupArgs),
    /// Show today's notes
    Today,
    /// Show one day: today, yesterday, -N (days ago) or YYYY-MM-DD
    Show {
        #[arg(default_value = "today", allow_negative_numbers = true)]
        date: String,
        /// Print the Markdown file as it is
        #[arg(long)]
        raw: bool,
    },
    /// Open a day's file in your editor
    Edit {
        #[arg(default_value = "today", allow_negative_numbers = true)]
        date: String,
    },
    /// List notes, one per line [default: the last 7 days]
    #[command(alias = "ls")]
    List {
        #[command(flatten)]
        period: Period,
        #[command(flatten)]
        filter: Filter,
        /// Only this kind of note
        #[arg(short, long, value_enum)]
        kind: Option<Kind>,
    },
    /// Search all notes, ignoring upper and lower case
    Search {
        #[arg(required = true)]
        words: Vec<String>,
    },
    /// Print whole days as one Markdown document [default: the last 7 days]
    Export {
        #[command(flatten)]
        period: Period,
    },
    /// Sync notes with your private repo
    #[command(alias = "push")]
    Sync,
    /// Choose where notes live (asks a few questions; flags skip them)
    #[command(alias = "init")]
    Setup(SetupArgs),
    /// Show or change settings
    Config {
        #[command(subcommand)]
        action: ConfigAction,
    },
    /// Print a shell completion script
    Completions {
        #[arg(value_enum)]
        shell: clap_complete::Shell,
    },
}

#[derive(Args, Debug)]
pub struct AddArgs {
    /// The note; quotes are optional
    pub text: Vec<String>,
    /// What kind of note it is
    #[arg(short, long, value_enum, default_value_t = Kind::Note)]
    pub kind: Kind,
    #[command(flatten)]
    pub labels: Labels,
    /// Write it on another day: yesterday, -N or YYYY-MM-DD
    #[arg(long, value_name = "DATE", allow_negative_numbers = true)]
    pub on: Option<String>,
}

#[derive(Args, Debug)]
pub struct Labels {
    /// Add a tag (repeatable)
    #[arg(short, long = "tag", value_name = "TAG")]
    pub tags: Vec<String>,
    /// Project name [default: the Git repo you are in]
    #[arg(short, long)]
    pub project: Option<String>,
    /// Leave the project out
    #[arg(long, conflicts_with = "project")]
    pub no_project: bool,
}

#[derive(Args, Debug)]
pub struct TodoArgs {
    /// The todo; leave it out to list open todos
    pub text: Vec<String>,
    #[command(flatten)]
    pub labels: Labels,
}

#[derive(Args, Debug)]
pub struct StandupArgs {
    /// Start here instead: yesterday, -N or YYYY-MM-DD
    #[arg(long, value_name = "DATE", allow_negative_numbers = true)]
    pub since: Option<String>,
    /// Only this project
    #[arg(short, long)]
    pub project: Option<String>,
    /// Leave out your commits in the repo you are in
    #[arg(long)]
    pub no_commits: bool,
}

#[derive(Args, Debug)]
pub struct Filter {
    /// Only notes with this tag
    #[arg(short, long)]
    pub tag: Option<String>,
    /// Only notes from this project
    #[arg(short, long)]
    pub project: Option<String>,
}

#[derive(Args, Debug)]
pub struct Period {
    /// This week, from Monday
    #[arg(long, conflicts_with_all = ["month", "days"])]
    week: bool,
    /// This calendar month
    #[arg(long, conflicts_with = "days")]
    month: bool,
    /// The last N days, including today
    #[arg(long, value_name = "N")]
    days: Option<u32>,
}

impl Period {
    pub fn start(&self, today: NaiveDate) -> NaiveDate {
        if self.week {
            today - Duration::days(today.weekday().num_days_from_monday().into())
        } else if self.month {
            today.with_day(1).unwrap_or(today)
        } else {
            let days = i64::from(self.days.unwrap_or(7).max(1));
            // A huge N simply means "everything".
            today
                .checked_sub_signed(Duration::days(days - 1))
                .unwrap_or(NaiveDate::MIN)
        }
    }
}

#[derive(Args, Debug)]
pub struct SetupArgs {
    /// Folder for the notes [default: ~/.local/share/yester/notes]
    #[arg(long)]
    pub path: Option<String>,
    /// Any Git remote you already have (keep it private)
    #[arg(long, value_name = "URL", conflicts_with_all = ["github", "local"])]
    pub remote: Option<String>,
    /// Use or create the private GitHub repo NAME or OWNER/NAME
    #[arg(long, value_name = "NAME", conflicts_with = "local")]
    pub github: Option<String>,
    /// Keep notes on this computer only
    #[arg(long)]
    pub local: bool,
}

#[derive(Subcommand, Debug)]
pub enum ConfigAction {
    /// Print the settings
    Show,
    /// Change settings; an empty string clears a value
    Set(ConfigSetArgs),
}

#[derive(Args, Debug)]
pub struct ConfigSetArgs {
    /// Folder with the notes
    #[arg(long)]
    pub path: Option<String>,
    /// Git remote for syncing
    #[arg(long, value_name = "URL")]
    pub remote: Option<String>,
    /// Commit after every change
    #[arg(long, value_name = "BOOL")]
    pub auto_commit: Option<bool>,
    /// Sync after every change
    #[arg(long, value_name = "BOOL")]
    pub auto_push: Option<bool>,
    /// Label notes with the Git repo you are in
    #[arg(long, value_name = "BOOL")]
    pub track_project: Option<bool>,
    /// Editor command, such as "code --wait"
    #[arg(long)]
    pub editor: Option<String>,
}

#[cfg(test)]
mod tests {
    use super::*;
    use clap::CommandFactory;

    #[test]
    fn definition_is_valid() {
        Cli::command().debug_assert();
    }

    #[test]
    fn period_start() {
        let date = |s: &str| s.parse::<NaiveDate>().unwrap();
        let today = date("2026-12-17"); // Thursday
        let start = |week, month, days| Period { week, month, days }.start(today);
        assert_eq!(start(false, false, None), date("2026-12-11"));
        assert_eq!(start(true, false, None), date("2026-12-14"));
        assert_eq!(start(false, true, None), date("2026-12-01"));
        assert_eq!(start(false, false, Some(1)), today);
        assert_eq!(start(false, false, Some(u32::MAX)), NaiveDate::MIN);
    }
}
