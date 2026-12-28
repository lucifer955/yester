//! One file per command, or per small group of related commands.

mod add;
mod config;
mod read;
mod setup;
mod standup;
mod todo;
mod view;

use crate::cli::{Cli, Command};
use crate::config::Config;
use crate::journal::Journal;
use crate::{git, project};
use anstream::AutoStream;
use anyhow::Result;
use chrono::{Local, NaiveDate};
use clap::CommandFactory;
use std::io::{Stdout, Write};

/// What every command needs.
struct App {
    config: Config,
    today: NaiveDate,
    /// Standard output. Leaves colours out when it isn't a terminal.
    out: AutoStream<Stdout>,
}

pub fn run(cli: Cli) -> Result<()> {
    // Completions must work even when the config file is broken.
    if let Some(Command::Completions { shell }) = cli.command {
        clap_complete::generate(shell, &mut Cli::command(), "yester", &mut std::io::stdout());
        return Ok(());
    }

    let mut app = App {
        config: Config::load()?,
        today: Local::now().date_naive(),
        out: anstream::stdout(),
    };
    match cli.command {
        None => read::home(&mut app),
        Some(command) => app.run(command),
    }
}

impl App {
    fn run(&mut self, command: Command) -> Result<()> {
        match command {
            Command::Add(args) => add::run(self, args),
            Command::Todo(args) if args.text.is_empty() => todo::list(self, args.labels),
            Command::Todo(args) => todo::add(self, args),
            Command::Done { which } => todo::done(self, &which),
            Command::Standup(args) => standup::run(self, args),
            Command::Today => read::show(self, "today", false),
            Command::Show { date, raw } => read::show(self, &date, raw),
            Command::Edit { date } => read::edit(self, &date),
            Command::List {
                period,
                filter,
                kind,
            } => read::list(self, &period, &filter, kind),
            Command::Search { words } => read::search(self, &words.join(" ")),
            Command::Export { period } => read::export(self, &period),
            Command::Sync => self.sync(),
            Command::Setup(args) => setup::run(self, args),
            Command::Config { action } => config::run(self, action),
            Command::Completions { .. } => unreachable!("handled before loading the config"),
        }
    }

    fn journal(&self) -> Result<Journal> {
        self.config.notes_root().map(Journal::new)
    }

    /// The name of the project you are in, unless tracking is turned off.
    fn current_project(&self, journal: &Journal) -> Option<String> {
        let track = self.config.track_project();
        track
            .then(|| project::current(journal.root()))?
            .map(|p| p.name)
    }

    /// Commit, and sync if wanted, after a change to the notes. Hold
    /// [`git::lock`] from before the change until this returns.
    fn save(&self, journal: &Journal, message: &str) -> Result<()> {
        if !self.config.auto_commit() {
            return Ok(());
        }
        git::commit_all(journal.root(), message)?;
        if self.config.auto_push()
            && let Err(err) = git::sync(journal.root())
        {
            anstream::eprintln!("warning: saved on this computer, but not synced: {err:#}");
        }
        Ok(())
    }

    fn sync(&mut self) -> Result<()> {
        let journal = self.journal()?;
        let _lock = git::lock(journal.root())?;
        git::sync(journal.root())?;
        writeln!(self.out, "Synced {}", journal.root().display())?;
        Ok(())
    }
}
