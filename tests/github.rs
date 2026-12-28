//! Connecting to GitHub, against a fake one.
#![cfg(unix)]

mod support;

use std::path::PathBuf;
use std::process::{Command, Output};
use support::{Machine, bare_remote};
use tempfile::TempDir;

/// A stand-in for GitHub: fake `gh` and `ssh` commands, local bare repos as
/// the GitHub repos, and a separate folder for the anonymous "is it public?"
/// check. Behaviour is switched with flag files (`logged_out`, `deny_create`, `no_access`,
/// `no_ssh`), and every gh call is logged to `calls`.
struct FakeGithub {
    dir: TempDir,
}

impl FakeGithub {
    fn new() -> Self {
        use std::os::unix::fs::PermissionsExt;
        let fake = FakeGithub {
            dir: TempDir::new().unwrap(),
        };
        let root = fake.dir.path();
        for sub in ["bin", "bin-no-gh", "remotes", "anon"] {
            std::fs::create_dir_all(root.join(sub)).unwrap();
        }
        let state = root.display();
        let gh = format!(
            r#"#!/bin/sh
echo "$*" >> "{state}/calls"
case "$1 $2" in
  "--version "*) echo "gh fake" ;;
  "auth status")
    [ -f "{state}/logged_out" ] && exit 1
    if [ -f "{state}/no_access" ]; then echo "  - Token: github_pat_****" >&2; fi
    exit 0 ;;
  "auth setup-git") exit 0 ;;
  "auth login") exit 1 ;;
  "api user") echo tester ;;
  "repo create")
    if [ -f "{state}/deny_create" ]; then
      echo "GraphQL: Resource not accessible by personal access token (createRepository)" >&2; exit 1
    fi
    if [ -d "{state}/closed/$3.git" ]; then
      echo "GraphQL: Name already exists on this account (createRepository)" >&2; exit 1
    fi
    if [ -f "{state}/no_access" ]; then where=closed; else where=remotes; fi
    git init -q --bare -b main "{state}/$where/$3.git" ;;
  *) echo "unexpected gh call: $*" >&2; exit 1 ;;
esac
"#
        );
        let ssh = format!(
            r#"#!/bin/sh
if [ -f "{state}/no_ssh" ]; then echo "git@github.com: Permission denied (publickey)." >&2; exit 255; fi
echo "Hi tester! You've successfully authenticated, but GitHub does not provide shell access." >&2
exit 1
"#
        );
        let write = |path: PathBuf, body: &str| {
            std::fs::write(&path, body).unwrap();
            std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
        };
        write(root.join("bin/gh"), &gh);
        write(root.join("bin/ssh"), &ssh);
        write(root.join("bin-no-gh/ssh"), &ssh);
        // bin-no-gh is the whole PATH for "no gh installed", so it needs git.
        let git = std::env::split_paths(&std::env::var_os("PATH").unwrap())
            .map(|dir| dir.join("git"))
            .find(|path| path.is_file())
            .expect("git on PATH");
        std::os::unix::fs::symlink(git, root.join("bin-no-gh/git")).unwrap();
        fake
    }

    /// A machine whose yester talks to this fake GitHub.
    fn machine(&self, with_gh: bool) -> Machine {
        let root = self.dir.path();
        let path = if with_gh {
            let mut paths = vec![root.join("bin")];
            paths.extend(std::env::split_paths(&std::env::var_os("PATH").unwrap()));
            std::env::join_paths(paths).unwrap()
        } else {
            root.join("bin-no-gh").into_os_string()
        };
        let mut machine = Machine::new();
        machine.path = Some(path);
        machine.env = vec![
            (
                "YESTER_GITHUB_SSH".to_string(),
                format!("{}/remotes/", root.display()),
            ),
            (
                "YESTER_GITHUB_URL".to_string(),
                format!("file://{}/anon", root.display()),
            ),
        ];
        machine
    }

    fn flag(&self, name: &str) {
        std::fs::write(self.dir.path().join(name), "").unwrap();
    }

    /// Create the "GitHub" repo by hand, as a user would on github.com.
    fn create_repo(&self, full_name: &str) {
        bare_remote(&self.dir.path().join(format!("remotes/{full_name}.git")));
    }

    /// Make the repo readable without logging in.
    fn make_public(&self, full_name: &str) {
        bare_remote(&self.dir.path().join(format!("anon/{full_name}.git")));
    }

    fn remote_log(&self, full_name: &str) -> String {
        let repo = self.dir.path().join(format!("remotes/{full_name}.git"));
        let output = Command::new("git")
            .arg("--git-dir")
            .arg(repo)
            .args(["log", "--oneline", "main"])
            .output()
            .unwrap();
        String::from_utf8_lossy(&output.stdout).into_owned()
    }

    fn calls(&self) -> String {
        std::fs::read_to_string(self.dir.path().join("calls")).unwrap_or_default()
    }
}

fn setup_github(machine: &Machine, name: &str) -> Output {
    machine.yester(&[
        "setup",
        "--path",
        machine.notes().to_str().unwrap(),
        "--github",
        name,
    ])
}

fn assert_not_set_up(machine: &Machine) {
    assert!(!machine.notes().exists());
    assert_eq!(machine.yester(&["today"]).status.code(), Some(1));
}

fn stdout_of(output: &Output) -> String {
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8_lossy(&output.stdout).into_owned()
}

#[test]
fn github_full_login_creates_then_reuses_repo() {
    let github = FakeGithub::new();

    let laptop = github.machine(true);
    let out = stdout_of(&setup_github(&laptop, "my-notes"));
    assert!(
        out.contains("Created private GitHub repo tester/my-notes"),
        "{out}"
    );
    laptop.ok(&["add", "hello from laptop"]);
    laptop.ok(&["sync"]);

    // Second machine: the same name finds the existing repo and downloads the notes.
    let desktop = github.machine(true);
    let out = stdout_of(&setup_github(&desktop, "my-notes"));
    assert!(out.contains("Using GitHub repo tester/my-notes"), "{out}");
    assert!(desktop.ok(&["today"]).contains("hello from laptop"));

    let calls = github.calls();
    assert_eq!(calls.matches("repo create").count(), 1, "{calls}");
    assert!(
        calls.contains("repo create tester/my-notes --private"),
        "{calls}"
    );
}

#[test]
fn github_fine_grained_token_creates_repo_in_browser() {
    let github = FakeGithub::new();
    github.flag("deny_create");
    let machine = github.machine(true);

    // gh may not create repos: setup explains, links the pre-filled page and changes nothing.
    let output = setup_github(&machine, "my-notes");
    assert!(!output.status.success());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("Resource not accessible by personal access token"),
        "{stderr}"
    );
    assert!(
        stderr.contains("https://github.com/new?owner=tester&name=my-notes&visibility=private"),
        "{stderr}"
    );
    assert!(stderr.contains("run the same command again"), "{stderr}");
    assert_not_set_up(&machine);

    // The user creates it on github.com; running setup again just works.
    github.create_repo("tester/my-notes");
    let out = stdout_of(&setup_github(&machine, "my-notes"));
    assert!(out.contains("Using GitHub repo tester/my-notes"), "{out}");
    machine.ok(&["add", "pushed over ssh"]);
    machine.ok(&["sync"]);
    assert!(
        github
            .remote_log("tester/my-notes")
            .contains("note: pushed over ssh")
    );
}

#[test]
fn github_works_with_ssh_key_and_no_gh() {
    let github = FakeGithub::new();
    let machine = github.machine(false);

    // Username comes from the SSH greeting; without gh the repo must be created by hand.
    let output = setup_github(&machine, "my-notes");
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(!output.status.success());
    assert!(
        stderr.contains("gh is not installed or not logged in"),
        "{stderr}"
    );
    assert!(stderr.contains("owner=tester&name=my-notes"), "{stderr}");
    assert_not_set_up(&machine);

    github.create_repo("tester/my-notes");
    let out = stdout_of(&setup_github(&machine, "my-notes"));
    assert!(out.contains("Using GitHub repo tester/my-notes"), "{out}");
    assert!(out.contains("Synced"), "{out}");
}

#[test]
fn github_setup_refuses_public_repo() {
    let github = FakeGithub::new();
    github.create_repo("tester/my-notes");
    github.make_public("tester/my-notes");
    let machine = github.machine(true);

    let output = setup_github(&machine, "my-notes");
    assert!(!output.status.success());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("tester/my-notes is a public repo"),
        "{stderr}"
    );
    assert_not_set_up(&machine);
}

#[test]
fn github_token_can_create_the_repo_but_not_open_it() {
    let github = FakeGithub::new();
    github.flag("no_access");
    github.flag("no_ssh");
    let machine = github.machine(true);

    // The first run creates the repo, the second finds that it exists.
    for _ in 0..2 {
        let output = setup_github(&machine, "my-notes");
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert!(!output.status.success());
        assert!(
            stderr.contains("tester/my-notes exists on GitHub"),
            "{stderr}"
        );
        assert!(
            stderr.contains("Under \"Repository access\", add my-notes"),
            "{stderr}"
        );
        assert!(stderr.contains("run the same command again"), "{stderr}");
        assert_not_set_up(&machine);
    }

    // Once the user can open the repo, running setup again just works.
    // (The fake can't tell logged-in HTTPS from anonymous, so use SSH here.)
    let root = github.dir.path();
    std::fs::remove_file(root.join("no_ssh")).unwrap();
    std::fs::create_dir_all(root.join("remotes/tester")).unwrap();
    std::fs::rename(
        root.join("closed/tester/my-notes.git"),
        root.join("remotes/tester/my-notes.git"),
    )
    .unwrap();
    let out = stdout_of(&setup_github(&machine, "my-notes"));
    assert!(out.contains("Using GitHub repo"), "{out}");
    assert!(out.contains("Synced"), "{out}");
}
