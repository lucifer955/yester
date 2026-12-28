//! `yester config`

use super::App;
use crate::cli::ConfigAction;
use crate::{config, git};
use anyhow::Result;
use std::io::Write;

pub fn run(app: &mut App, action: ConfigAction) -> Result<()> {
    let ConfigAction::Set(new) = action else {
        writeln!(app.out, "# {}", config::config_path()?.display())?;
        write!(app.out, "{}", app.config.to_yaml()?)?;
        return Ok(());
    };

    let settings = &mut app.config;
    if let Some(path) = new.path {
        settings.notes_path = none_if_empty(path);
    }
    if let Some(remote) = new.remote {
        settings.remote = none_if_empty(remote);
        if let (Some(url), Ok(root)) = (&settings.remote, settings.notes_root()) {
            git::set_remote(&root, url)?;
        }
    }
    if let Some(editor) = new.editor {
        settings.editor = none_if_empty(editor);
    }
    settings.auto_commit = new.auto_commit.or(settings.auto_commit);
    settings.auto_push = new.auto_push.or(settings.auto_push);
    settings.track_project = new.track_project.or(settings.track_project);

    let path = settings.save()?;
    writeln!(app.out, "Updated {}", path.display())?;
    Ok(())
}

fn none_if_empty(value: String) -> Option<String> {
    Some(value).filter(|value| !value.trim().is_empty())
}
