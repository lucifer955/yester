//! Runs the real yester binary with an isolated home folder.
#![allow(dead_code)] // Each test file uses a part of this.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use tempfile::TempDir;

pub struct Machine {
    pub home: TempDir,
    /// Replacement PATH (used for fake `gh` and `ssh`).
    pub path: Option<std::ffi::OsString>,
    /// Extra environment variables. An empty value removes one.
    pub env: Vec<(String, String)>,
}

impl Machine {
    pub fn new() -> Self {
        Machine {
            home: TempDir::new().unwrap(),
            path: None,
            env: Vec::new(),
        }
    }

    pub fn notes(&self) -> PathBuf {
        self.home.path().join("notes")
    }

    pub fn yester(&self, args: &[&str]) -> Output {
        self.yester_in(self.home.path(), args)
    }

    /// Run yester from another folder.
    pub fn yester_in(&self, folder: &Path, args: &[&str]) -> Output {
        let home = self.home.path();
        let mut command = Command::new(env!("CARGO_BIN_EXE_yester"));
        if let Some(path) = &self.path {
            command.env("PATH", path);
        }
        isolate(&mut command, home);
        for (name, value) in &self.env {
            match value.as_str() {
                "" => command.env_remove(name),
                value => command.env(name, value),
            };
        }
        command.args(args).current_dir(folder).output().unwrap()
    }

    /// A machine with notes of its own, not synced anywhere.
    pub fn with_notes() -> Self {
        let machine = Machine::new();
        machine.ok(&["setup", "--path", machine.notes().to_str().unwrap()]);
        machine
    }

    /// Run yester, assert success and return stdout.
    pub fn ok(&self, args: &[&str]) -> String {
        self.ok_in(self.home.path(), args)
    }

    pub fn ok_in(&self, folder: &Path, args: &[&str]) -> String {
        let output = self.yester_in(folder, args);
        assert!(
            output.status.success(),
            "yester {args:?} failed:\n{}",
            String::from_utf8_lossy(&output.stderr)
        );
        String::from_utf8_lossy(&output.stdout).into_owned()
    }

    /// Run yester, assert failure and return stderr.
    pub fn fails(&self, args: &[&str]) -> String {
        let output = self.yester(args);
        assert!(
            !output.status.success(),
            "yester {args:?} should have failed"
        );
        String::from_utf8_lossy(&output.stderr).into_owned()
    }

    /// Run git and return stdout.
    pub fn git(&self, folder: &Path, args: &[&str]) -> String {
        let mut command = Command::new("git");
        isolate(&mut command, self.home.path());
        let output = command.arg("-C").arg(folder).args(args).output().unwrap();
        assert!(
            output.status.success(),
            "git {args:?} failed:\n{}",
            String::from_utf8_lossy(&output.stderr)
        );
        String::from_utf8_lossy(&output.stdout).into_owned()
    }

    /// A Git repo to work in, with one commit.
    pub fn project(&self, name: &str) -> PathBuf {
        let folder = self.home.path().join(name);
        std::fs::create_dir_all(&folder).unwrap();
        self.git(&folder, &["init", "-q", "-b", "main"]);
        self.git(&folder, &["config", "user.email", "test@example.com"]);
        self.git(
            &folder,
            &["commit", "-q", "--allow-empty", "-m", "Speed up the build"],
        );
        folder
    }
}

/// Keep yester and git away from the real user's config and identity.
pub fn isolate(command: &mut Command, home: &Path) {
    let git_config = home.join(".gitconfig-test");
    if !git_config.exists() {
        std::fs::write(&git_config, "").unwrap();
    }
    command
        .env("HOME", home)
        .env("XDG_CONFIG_HOME", home.join(".config"))
        .env("XDG_DATA_HOME", home.join(".local/share"))
        .env("YESTER_CONFIG", home.join("yester-config.yaml"))
        .env("GIT_CONFIG_GLOBAL", &git_config)
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("GIT_AUTHOR_NAME", "Test")
        .env("GIT_AUTHOR_EMAIL", "test@example.com")
        .env("GIT_COMMITTER_NAME", "Test")
        .env("GIT_COMMITTER_EMAIL", "test@example.com")
        .env("EDITOR", "false")
        .env_remove("VISUAL");
}

/// An empty repo that stands in for a private remote.
pub fn bare_remote(path: &Path) -> String {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    let status = Command::new("git")
        .args(["init", "-q", "--bare", "-b", "main"])
        .arg(path)
        .status()
        .unwrap();
    assert!(status.success());
    path.to_string_lossy().into_owned()
}
