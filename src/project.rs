//! What yester learns from the Git repo you are working in.

use crate::git;
use chrono::NaiveDate;
use std::path::{Path, PathBuf};

/// The Git repo around the current folder.
pub struct Project {
    pub name: String,
    root: PathBuf,
}

#[derive(Debug, Clone)]
pub struct Commit {
    pub date: NaiveDate,
    pub hash: String,
    pub subject: String,
}

/// The project you are in, if any. The notes repo and a home folder kept in
/// Git (dotfiles) don't count.
pub fn current(notes_root: &Path) -> Option<Project> {
    let root = PathBuf::from(git::run("git", &["rev-parse", "--show-toplevel"]).ok()?);
    let is = |other: &Path| match (root.canonicalize(), other.canonicalize()) {
        (Ok(a), Ok(b)) => a == b,
        _ => false,
    };
    if is(notes_root) || dirs::home_dir().is_some_and(|home| is(&home)) {
        return None;
    }
    let name = main_folder(&root)
        .unwrap_or_else(|| root.clone())
        .file_name()?
        .to_string_lossy()
        .into_owned();
    Some(Project { name, root })
}

/// The main checkout, so that worktrees share one project name.
fn main_folder(root: &Path) -> Option<PathBuf> {
    let git_dir = PathBuf::from(git::git(root, &["rev-parse", "--git-common-dir"]).ok()?);
    let git_dir = root.join(git_dir).canonicalize().ok()?;
    (git_dir.file_name()? == ".git").then(|| git_dir.parent().map(Path::to_path_buf))?
}

impl Project {
    /// Your commits on any local branch since the start of `since`, oldest first.
    pub fn my_commits(&self, since: NaiveDate) -> Vec<Commit> {
        let Ok(email) = git::git(&self.root, &["config", "user.email"]) else {
            return Vec::new();
        };
        let log = git::git(
            &self.root,
            &[
                "log",
                "--branches",
                "--no-merges",
                "--reverse",
                "--fixed-strings",
                &format!("--author=<{email}>"),
                &format!("--since={since} 00:00:00"),
                "--date=short-local",
                "--format=%cd%x09%h%x09%s",
            ],
        );
        log.unwrap_or_default()
            .lines()
            .filter_map(parse_commit)
            .collect()
    }
}

fn parse_commit(line: &str) -> Option<Commit> {
    let mut parts = line.splitn(3, '\t');
    Some(Commit {
        date: parts.next()?.parse().ok()?,
        hash: parts.next()?.to_string(),
        subject: parts.next()?.to_string(),
    })
}
