//! `yester setup`

use super::App;
use crate::cli::SetupArgs;
use crate::config::{self, expand_home};
use crate::journal::Journal;
use crate::{git, github, prompt};
use anyhow::{Context, Result, bail};
use std::fs;
use std::io::{IsTerminal, Write};
use std::path::Path;

pub fn run(app: &mut App, args: SetupArgs) -> Result<()> {
    git::run("git", &["--version"])?; // Everything below needs it.
    let SetupArgs {
        path,
        mut remote,
        mut github,
        local,
    } = args;
    let can_ask = std::io::stdin().is_terminal();
    let guided = can_ask && !local && path.is_none() && remote.is_none() && github.is_none();

    let default_root = config::default_notes_path()?;
    let mut root = path.map_or_else(|| default_root.clone(), |path| expand_home(&path));
    if guided {
        writeln!(app.out, "Press Enter to accept the [default].\n")?;
        let answer = prompt::ask(
            "Where should your notes live?",
            &default_root.to_string_lossy(),
        )?;
        root = expand_home(&answer);
        if prompt::confirm("Keep a copy in a private GitHub repo?")? {
            writeln!(
                app.out,
                "\nThat needs a private repo, and a GitHub login on this computer that can write to it.\n\
                 yester creates the repo if it can, and tells you if there is something left to do.\n"
            )?;
            github = Some(prompt::ask("Name of the repo", "yester-notes")?);
        }
    }
    let root = std::path::absolute(root)?;

    if let Some(name) = github
        && let Some(repo) = github::connect(&name, can_ask)?
    {
        let what = if repo.created {
            "Created private"
        } else {
            "Using"
        };
        writeln!(app.out, "{what} GitHub repo {}", repo.full_name)?;
        remote = Some(repo.url);
        if guided {
            app.config.auto_push = Some(prompt::confirm("Sync after every note?")?);
        }
    }

    let what = prepare_repo(&root, remote.as_deref())?;
    writeln!(app.out, "{what} {}", root.display())?;
    let lock = git::lock(&root)?;
    git::ensure_identity(&root)?;
    ensure_union_merge(&root)?;
    git::commit_all(&root, "yester setup")?;

    app.config.notes_path = Some(root.to_string_lossy().into_owned());
    app.config.remote = remote;
    let saved_to = app.config.save()?;
    writeln!(app.out, "Saved settings to {}", saved_to.display())?;

    if app.config.remote.is_none() {
        writeln!(
            app.out,
            "Notes stay on this computer. Add a private repo later with \
             `yester setup --github <name>`."
        )?;
    } else if let Err(err) = git::sync(&root) {
        anstream::eprintln!("warning: could not sync yet. Try `yester sync` later: {err:#}");
    } else {
        writeln!(app.out, "Synced with your repo.")?;
    }
    drop(lock);
    writeln!(app.out, "\nReady. Try: yester add my first note")?;
    Ok(())
}

/// Reuse, download or create the notes repo. Returns what happened.
fn prepare_repo(root: &Path, remote: Option<&str>) -> Result<&'static str> {
    if root.join(".git").exists() {
        // yester commits and syncs everything in its folder.
        if !Journal::new(root.to_path_buf()).is_for_notes()? {
            bail!(
                "{} is a Git repo with other files in it. Notes need a folder of their own: \
                 choose another with --path.",
                root.display()
            );
        }
        if let Some(url) = remote {
            git::set_remote(root, url)?;
        }
        return Ok("Using the notes in");
    }

    let (branches, _spinner) = match remote {
        Some(url) => git::contact(&["ls-remote", "--heads", url], "Looking for notes")?,
        None => Default::default(),
    };
    if let (false, Some(url)) = (branches.is_empty(), remote) {
        let is_empty = fs::read_dir(root).map_or(true, |mut files| files.next().is_none());
        if !is_empty {
            bail!(
                "{} is not empty. Choose an empty folder with --path.",
                root.display()
            );
        }
        git::run("git", &["clone", "-q", url, &root.to_string_lossy()])?;
        if !Journal::new(root.to_path_buf()).is_for_notes()? {
            // It was missing or empty before the clone, so nothing is lost.
            fs::remove_dir_all(root)?;
            bail!("{url} has other files in it. Notes need a repo of their own.");
        }
        return Ok("Downloaded your notes to");
    }

    fs::create_dir_all(root).with_context(|| format!("could not create {}", root.display()))?;
    git::git(root, &["init", "-q", "-b", "main"])?;
    if let Some(url) = remote {
        git::set_remote(root, url)?;
    }
    Ok("Created your notes in")
}

/// Let Git keep both sides when two computers add notes to the same day.
fn ensure_union_merge(root: &Path) -> Result<()> {
    const RULE: &str = "*.md merge=union";
    let path = root.join(".gitattributes");
    let mut rules = fs::read_to_string(&path).unwrap_or_default();
    if rules.lines().any(|line| line.trim() == RULE) {
        return Ok(());
    }
    if !rules.is_empty() && !rules.ends_with('\n') {
        rules.push('\n');
    }
    rules.push_str(RULE);
    rules.push('\n');
    fs::write(&path, rules).with_context(|| format!("could not write {}", path.display()))
}
