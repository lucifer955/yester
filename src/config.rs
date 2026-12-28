//! User settings, stored as YAML.

use anyhow::{Context, Result, bail};
use serde::{Deserialize, Serialize};
use std::fs;
use std::io::ErrorKind;
use std::path::PathBuf;

/// Every setting is optional, so config files from other versions keep working.
#[derive(Debug, Default, Deserialize, Serialize)]
pub struct Config {
    /// Local clone of the notes repo.
    pub notes_path: Option<String>,
    /// Git remote of the notes repo.
    pub remote: Option<String>,
    /// Commit after every change (default: true).
    pub auto_commit: Option<bool>,
    /// Sync after every change (default: false).
    pub auto_push: Option<bool>,
    /// Label notes with the Git repo you are in (default: true).
    pub track_project: Option<bool>,
    /// Editor command; falls back to $VISUAL, $EDITOR, then `nano` (`notepad` on Windows).
    pub editor: Option<String>,
}

/// `$YESTER_CONFIG` if set, else `yester/config.yaml` in the user's config folder.
pub fn config_path() -> Result<PathBuf> {
    if let Some(path) = std::env::var_os("YESTER_CONFIG").filter(|p| !p.is_empty()) {
        return Ok(PathBuf::from(path));
    }
    let base = dirs::config_dir().context("could not find your config folder")?;
    Ok(base.join("yester").join("config.yaml"))
}

pub fn default_notes_path() -> Result<PathBuf> {
    let base = dirs::data_dir().context("could not find your data folder")?;
    Ok(base.join("yester").join("notes"))
}

/// Expand a leading `~` to the home folder.
pub fn expand_home(path: &str) -> PathBuf {
    let rest = match path {
        "~" => Some(""),
        _ => path.strip_prefix("~/").or_else(|| path.strip_prefix("~\\")),
    };
    match (rest, dirs::home_dir()) {
        (Some(""), Some(home)) => home,
        (Some(rest), Some(home)) => home.join(rest),
        _ => PathBuf::from(path),
    }
}

impl Config {
    pub fn load() -> Result<Config> {
        let path = config_path()?;
        let yaml = match fs::read_to_string(&path) {
            Ok(yaml) => yaml,
            Err(err) if err.kind() == ErrorKind::NotFound => return Ok(Config::default()),
            Err(err) => return Err(err).context(format!("could not read {}", path.display())),
        };
        if yaml.trim().is_empty() {
            return Ok(Config::default());
        }
        serde_norway::from_str(&yaml)
            .with_context(|| format!("invalid config file {}", path.display()))
    }

    pub fn save(&self) -> Result<PathBuf> {
        let path = config_path()?;
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)
                .with_context(|| format!("could not create {}", parent.display()))?;
        }
        fs::write(&path, self.to_yaml()?)
            .with_context(|| format!("could not write {}", path.display()))?;
        Ok(path)
    }

    pub fn to_yaml(&self) -> Result<String> {
        Ok(serde_norway::to_string(self)?)
    }

    pub fn is_set_up(&self) -> bool {
        self.notes_path.is_some()
    }

    /// The folder with the notes. Fails if yester has not been set up.
    pub fn notes_root(&self) -> Result<PathBuf> {
        let Some(path) = &self.notes_path else {
            bail!("yester is not set up yet. Run `yester setup` first.");
        };
        let root = expand_home(path);
        if !root.join(".git").exists() {
            bail!(
                "{} is not a Git repo. Run `yester setup` to create it.",
                root.display()
            );
        }
        Ok(root)
    }

    pub fn auto_commit(&self) -> bool {
        self.auto_commit.unwrap_or(true)
    }

    pub fn auto_push(&self) -> bool {
        self.auto_push.unwrap_or(false)
    }

    pub fn track_project(&self) -> bool {
        self.track_project.unwrap_or(true)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_and_unknown_settings_are_fine() {
        let yaml = "notes_path: /tmp/notes\nfrom_the_future: 1\n";
        let config: Config = serde_norway::from_str(yaml).unwrap();
        assert_eq!(config.notes_path.as_deref(), Some("/tmp/notes"));
        assert_eq!(config.remote, None);
        assert!(config.auto_commit());
        assert!(!config.auto_push());
        assert!(config.track_project());
    }

    #[test]
    fn expands_home() {
        let home = dirs::home_dir().unwrap();
        assert_eq!(expand_home("~/notes"), home.join("notes"));
        assert_eq!(expand_home("/abs"), PathBuf::from("/abs"));
    }
}
