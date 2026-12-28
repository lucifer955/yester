//! yester must never touch the wrong files, or lose a note.

mod support;

use support::{Machine, bare_remote};

#[test]
fn setup_refuses_a_repo_with_other_files() {
    let machine = Machine::new();
    let app = machine.project("app");
    std::fs::write(app.join(".env"), "SECRET=1").unwrap();

    let error = machine.fails(&["setup", "--path", app.to_str().unwrap()]);
    assert!(error.contains("a folder of their own"), "{error}");
    assert_eq!(machine.git(&app, &["log", "--oneline"]).lines().count(), 1);
    assert!(!app.join(".gitattributes").exists());

    // The same project as a remote is refused too, and stays as it was.
    let remote = bare_remote(&machine.home.path().join("remote.git"));
    machine.git(&app, &["add", "-A"]);
    machine.git(&app, &["commit", "-q", "-m", "all"]);
    machine.git(&app, &["push", "-q", &remote, "main"]);
    let notes = machine.notes();
    let error = machine.fails(&[
        "setup",
        "--path",
        notes.to_str().unwrap(),
        "--remote",
        &remote,
    ]);
    assert!(error.contains("a repo of their own"), "{error}");
    assert!(!notes.exists());
}

#[test]
fn setup_accepts_a_new_repo_with_a_readme() {
    let machine = Machine::new();
    let folder = machine.project("my-notes");
    std::fs::write(folder.join("README.md"), "# My notes").unwrap();
    machine.ok(&["setup", "--path", folder.to_str().unwrap()]);
    machine.ok(&["add", "hello"]);
}

#[test]
fn works_inside_a_git_hook() {
    let mut machine = Machine::with_notes();
    let app = machine.project("app");
    // What Git sets while it runs a hook in a worktree.
    let git_dir = app.join(".git");
    machine.env = vec![
        ("GIT_DIR".into(), git_dir.to_str().unwrap().into()),
        (
            "GIT_INDEX_FILE".into(),
            git_dir.join("index").to_str().unwrap().into(),
        ),
    ];
    let saved = machine.ok_in(&app, &["add", "from a hook"]);
    assert!(saved.contains("@app"), "{saved}");

    assert_eq!(machine.git(&app, &["log", "--oneline"]).lines().count(), 1);
    let log = machine.git(&machine.notes(), &["log", "--format=%s"]);
    assert!(log.contains("note: from a hook"), "{log}");
}

#[test]
fn notes_added_at_the_same_time_are_all_kept() {
    let machine = Machine::with_notes();
    std::thread::scope(|scope| {
        for number in 0..8 {
            let machine = &machine;
            scope.spawn(move || machine.ok(&["add", &format!("parallel {number}")]));
        }
    });
    let list = machine.ok(&["list"]);
    assert_eq!(list.matches("parallel").count(), 8, "{list}");
    let status = machine.git(&machine.notes(), &["status", "--porcelain"]);
    assert_eq!(status, "");
}
