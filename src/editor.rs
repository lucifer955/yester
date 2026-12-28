//! Opening files in the user's editor.

use crate::config::Config;
use anyhow::{Context, Result, bail};
use std::fs;
use std::path::Path;
use std::process::Command;

pub fn open(config: &Config, path: &Path) -> Result<()> {
    let editor = editor_command(config);
    let status = process(&editor, path)
        .status()
        .with_context(|| format!("could not start the editor '{editor}'"))?;
    if !status.success() {
        bail!(
            "the editor '{editor}' stopped with {status}. \
             Choose another with `yester config set --editor <command>`."
        );
    }
    Ok(())
}

/// Write a new text in the editor and return it.
pub fn compose(config: &Config) -> Result<String> {
    // Only readable by this user, and deleted when dropped.
    let path = tempfile::Builder::new()
        .prefix("yester-")
        .suffix(".md")
        .tempfile()
        .context("could not create a temporary file")?
        .into_temp_path();
    open(config, &path)?;
    fs::read_to_string(&path).context("could not read the note back")
}

fn editor_command(config: &Config) -> String {
    let from_env = |name| std::env::var(name).ok().filter(|v: &String| !v.is_empty());
    let fallback = if cfg!(windows) { "notepad" } else { "nano" };
    config
        .editor
        .clone()
        .or_else(|| from_env("VISUAL"))
        .or_else(|| from_env("EDITOR"))
        .unwrap_or_else(|| fallback.to_string())
}

/// Run the editor through the system shell, so editors with arguments
/// (e.g. "code --wait") work.
#[cfg(not(windows))]
fn process(editor: &str, path: &Path) -> Command {
    let mut command = Command::new("sh");
    command
        .arg("-c")
        .arg(format!("{editor} \"$1\""))
        .arg("sh")
        .arg(path);
    command
}

#[cfg(windows)]
fn process(editor: &str, path: &Path) -> Command {
    use std::os::windows::process::CommandExt;
    // `cmd /S /C "..."` strips only the outer quotes, so the editor string is
    // used exactly as configured (quote it yourself if its path has spaces).
    let mut command = Command::new("cmd");
    command.raw_arg(format!("/S /C \"{editor} \"{}\"\"", path.display()));
    command
}
