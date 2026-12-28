//! Questions asked in the terminal.

use anyhow::{Context, Result};
use std::io::Write;

/// Ask a question. An empty answer means `default`.
pub fn ask(question: &str, default: &str) -> Result<String> {
    if default.is_empty() {
        print!("{question}: ");
    } else {
        print!("{question} [{default}]: ");
    }
    std::io::stdout().flush()?;
    let mut answer = String::new();
    std::io::stdin()
        .read_line(&mut answer)
        .context("could not read your answer")?;
    let answer = answer.trim();
    Ok(if answer.is_empty() { default } else { answer }.to_string())
}

/// Ask a yes or no question where Enter means yes.
pub fn confirm(question: &str) -> Result<bool> {
    let answer = ask(question, "Y/n")?;
    Ok(!matches!(answer.to_ascii_lowercase().as_str(), "n" | "no"))
}
