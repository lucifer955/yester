//! Running Git, and syncing the notes repo.

use crate::spinner::Spinner;
use anyhow::{Context, Result, anyhow, bail};
use std::fs::{File, TryLockError};
use std::io::ErrorKind;
use std::path::Path;
use std::process::Command;

/// Inside a Git hook, these point every Git command at the repo that runs the
/// hook. Without them, Git goes by the folder it runs in.
const HOOK_VARIABLES: [&str; 5] = [
    "GIT_DIR",
    "GIT_WORK_TREE",
    "GIT_INDEX_FILE",
    "GIT_COMMON_DIR",
    "GIT_OBJECT_DIRECTORY",
];

/// Run a program and return its trimmed output. A failure carries what the
/// program printed as the error.
pub fn run(program: &str, args: &[&str]) -> Result<String> {
    run_with_env(program, args, &[])
}

/// Like [`run`], with extra environment variables.
pub fn run_with_env(program: &str, args: &[&str], env: &[(&str, &str)]) -> Result<String> {
    let mut command = Command::new(program);
    for name in HOOK_VARIABLES {
        command.env_remove(name);
    }
    let output = command
        .args(args)
        .envs(env.iter().copied())
        .output()
        .map_err(|err| match err.kind() {
            ErrorKind::NotFound => anyhow!("`{program}` is not installed or not on your PATH"),
            _ => anyhow!("could not run `{program}`: {err}"),
        })?;
    let text = |bytes: &[u8]| String::from_utf8_lossy(bytes).trim().to_string();
    if !output.status.success() {
        let (stdout, stderr) = (text(&output.stdout), text(&output.stderr));
        let detail = if stderr.is_empty() { stdout } else { stderr };
        bail!("`{program} {}` failed: {detail}", args.join(" "));
    }
    Ok(text(&output.stdout))
}

/// Run Git inside `root`.
pub fn git(root: &Path, args: &[&str]) -> Result<String> {
    let root = root.to_string_lossy();
    let mut full = vec!["-C", root.as_ref()];
    full.extend_from_slice(args);
    run("git", &full)
}

/// Wait until no other yester is changing these notes. The lock is released
/// when the returned file is dropped.
pub fn lock(root: &Path) -> Result<File> {
    let git_dir = git(root, &["rev-parse", "--absolute-git-dir"])?;
    let path = Path::new(&git_dir).join("yester.lock");
    let file = File::options()
        .create(true)
        .truncate(false)
        .write(true) // Windows only locks files that are open for writing.
        .open(&path)
        .with_context(|| format!("could not open {}", path.display()))?;
    match file.try_lock() {
        Ok(()) => return Ok(file),
        Err(TryLockError::WouldBlock) => {
            let _spinner = Spinner::start("Waiting for another yester to finish");
            file.lock()
        }
        Err(TryLockError::Error(err)) => Err(err),
    }
    .context("could not lock the notes")?;
    Ok(file)
}

fn has_commits(root: &Path) -> bool {
    git(root, &["rev-parse", "--verify", "-q", "HEAD"]).is_ok()
}

fn has_remote(root: &Path) -> bool {
    git(root, &["remote", "get-url", "origin"]).is_ok()
}

/// Point `origin` at `url`, adding it if missing.
pub fn set_remote(root: &Path, url: &str) -> Result<()> {
    let action = if has_remote(root) { "set-url" } else { "add" };
    git(root, &["remote", action, "origin", url]).map(drop)
}

/// Git refuses to commit without a name and email. On a new computer, use a
/// stand-in for the notes repo only.
pub fn ensure_identity(root: &Path) -> Result<()> {
    if git(root, &["var", "GIT_COMMITTER_IDENT"]).is_err() {
        git(root, &["config", "user.name", "yester"])?;
        git(root, &["config", "user.email", "yester@localhost"])?;
    }
    Ok(())
}

/// Commit everything in the repo, if anything changed.
pub fn commit_all(root: &Path, message: &str) -> Result<()> {
    git(root, &["add", "-A"])?;
    if !git(root, &["status", "--porcelain"])?.is_empty() {
        git(root, &["commit", "-q", "-m", message])?;
    }
    Ok(())
}

/// Run a Git command that is the first to contact a remote. Returns its output,
/// and a spinner to keep while talking to the same remote. There is no spinner
/// when Git has to ask for a password, because it would draw over the question.
pub fn contact(args: &[&str], waiting: &'static str) -> Result<(String, Option<Spinner>)> {
    let never_ask = [
        ("GIT_TERMINAL_PROMPT", "0"),
        ("SSH_ASKPASS_REQUIRE", "force"),
        ("SSH_ASKPASS", "false"),
    ];
    let spinner = Spinner::start(waiting);
    if let Ok(output) = run_with_env("git", args, &never_ask) {
        return Ok((output, Some(spinner)));
    }
    drop(spinner);
    Ok((run("git", args)?, None))
}

/// Commit, rebase onto the remote branch and push.
pub fn sync(root: &Path) -> Result<()> {
    if !has_remote(root) {
        bail!("these notes stay on this computer. Connect a repo with `yester setup`.");
    }
    commit_all(root, "yester sync")?;
    let branch = git(root, &["symbolic-ref", "--short", "HEAD"])
        .context("the notes repo is in the middle of a Git operation")?;

    let folder = root.to_string_lossy();
    let find_branch = ["-C", &folder, "ls-remote", "--heads", "origin", &branch];
    let (on_remote, _spinner) = contact(&find_branch, "Syncing")?;
    if !on_remote.is_empty() {
        pull(root, &branch)?;
    }
    if has_commits(root) {
        git(root, &["push", "-q", "-u", "origin", &branch])?;
    }
    Ok(())
}

fn pull(root: &Path, branch: &str) -> Result<()> {
    if !has_commits(root) {
        return git(root, &["pull", "-q", "origin", branch]).map(drop);
    }
    let Err(err) = git(root, &["pull", "-q", "--rebase", "origin", branch]) else {
        return Ok(());
    };
    // Aborting only works after a conflict. It leaves the notes as they were.
    if git(root, &["rebase", "--abort"]).is_ok() {
        bail!(
            "this computer and the remote changed the same lines. Nothing was lost.\n\
             Run `git pull --rebase origin {branch}` in {} and resolve it there.",
            root.display()
        );
    }
    Err(err)
}
