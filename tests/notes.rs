//! Writing, finding and changing notes.

mod support;

use std::io::Write;
use std::process::{Command, Stdio};
use support::{Machine, isolate};

#[test]
fn a_new_user_is_told_what_to_do() {
    let machine = Machine::new();
    assert!(machine.ok(&[]).contains("yester setup"));
    assert!(machine.fails(&["add", "hello"]).contains("yester setup"));
}

#[test]
fn setup_works_without_a_git_identity() {
    let mut machine = Machine::new();
    let names = [
        "GIT_AUTHOR_NAME",
        "GIT_AUTHOR_EMAIL",
        "GIT_COMMITTER_NAME",
        "GIT_COMMITTER_EMAIL",
    ];
    machine.env = names.map(|name| (name.to_string(), String::new())).to_vec();
    machine.env.push(("EMAIL".to_string(), String::new()));
    std::fs::write(
        machine.home.path().join(".gitconfig-test"),
        "[user]\n\tuseConfigOnly = true\n",
    )
    .unwrap();
    machine.ok(&["setup", "--path", machine.notes().to_str().unwrap()]);
    machine.ok(&["add", "hello"]);
}

#[test]
fn add_list_and_search() {
    let machine = Machine::with_notes();
    machine.ok(&["add", "went", "for", "a", "run", "-t", "health"]);
    machine.ok(&["add", "-k", "decision", "use SQLite"]);
    machine.ok(&["add", "--on", "yesterday", "forgot", "this"]);

    let home = machine.ok(&[]);
    assert!(
        home.contains("went for a run") && home.contains("[decision]"),
        "{home}"
    );
    assert!(!home.contains("forgot this"), "{home}");
    assert!(machine.ok(&["show", "-1"]).contains("forgot this"));

    assert_eq!(machine.ok(&["list"]).lines().count(), 3);
    assert_eq!(machine.ok(&["list", "--days", "1"]).lines().count(), 2);
    assert!(
        machine
            .ok(&["list", "--tag", "#Health"])
            .contains("went for a run")
    );
    assert!(!machine.ok(&["list", "-k", "decision"]).contains("run"));
    assert!(
        machine
            .ok(&["search", "USE", "sqlite"])
            .contains("[decision]")
    );
    assert!(
        machine
            .ok(&["search", "nothing"])
            .contains("No notes found")
    );

    let export = machine.ok(&["export"]);
    assert_eq!(export.matches("\n\n# ").count(), 1, "{export}");

    // Setup and every note were committed.
    let log = machine.git(&machine.notes(), &["log", "--format=%s"]);
    assert_eq!(log.lines().count(), 4, "{log}");
    assert!(log.contains("decision: use SQLite"), "{log}");
}

#[test]
fn todos_from_start_to_finish() {
    let machine = Machine::with_notes();
    machine.ok(&["todo", "renew passport", "-t", "home"]);
    machine.ok(&["todo", "review", "billing", "PR"]);
    machine.ok(&["todo", "pay billing invoice"]);

    let todos = machine.ok(&["todo"]);
    assert!(todos.contains("  1  renew passport #home"), "{todos}");
    let filtered = machine.ok(&["todo", "-t", "home"]);
    assert_eq!(filtered.lines().count(), 1, "{filtered}");
    assert!(machine.ok(&[]).contains("3 open todos"));

    assert!(
        machine
            .fails(&["done", "billing"])
            .contains("matches 2 todos")
    );
    assert_eq!(
        machine.ok(&["todo"]),
        todos,
        "a failed done changes nothing"
    );
    machine.ok(&["done", "passport"]);
    machine.ok(&["done", "1", "2"]);
    assert!(machine.ok(&["todo"]).contains("No open todos"));
    assert_eq!(machine.ok(&["list", "-k", "done"]).lines().count(), 3);
}

#[test]
fn pasted_markdown_stays_one_note() {
    let machine = Machine::with_notes();
    let mut command = Command::new(env!("CARGO_BIN_EXE_yester"));
    isolate(&mut command, machine.home.path());
    let mut child = command
        .args(["add", "-t", "work"])
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .spawn()
        .unwrap();
    let text = b"Meeting\n\n## Actions\n- call Sam\n";
    child.stdin.take().unwrap().write_all(text).unwrap();
    assert!(child.wait().unwrap().success());

    let raw = machine.ok(&["show", "--raw"]);
    assert!(
        raw.ends_with("Meeting\n\n### Actions\n- call Sam\n"),
        "{raw}"
    );
    assert_eq!(machine.ok(&["list"]).lines().count(), 1);
}

#[test]
fn notes_written_by_hand_work() {
    let machine = Machine::with_notes();
    let folder = machine.notes().join("2026/02");
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(
        folder.join("2026-02-10.md"),
        "# 2026-02-10 Tuesday\n\n## 09:14 [todo] #home\n\nold todo\n\n## 10:00 [done]\n\nold done\n",
    )
    .unwrap();
    assert!(machine.ok(&["todo"]).contains("old todo #home"));
    machine.ok(&["done", "2026-02-10:1"]);
    assert!(machine.ok(&["search", "old todo"]).contains("[done]"));
    assert!(machine.ok(&["standup"]).contains("Finished: old todo"));
}

#[test]
fn edit_runs_configured_editor() {
    let machine = Machine::with_notes();
    machine.ok(&["add", "before edit"]);

    // An "editor" that appends a line to the file it is given: exercises the
    // shell invocation (sh on Unix, cmd on Windows) and the path quoting.
    machine.ok(&["config", "set", "--editor", "echo from-editor >>"]);
    machine.ok(&["edit"]);

    let raw = machine.ok(&["show", "--raw"]);
    assert!(
        raw.contains("before edit") && raw.contains("from-editor"),
        "{raw}"
    );
}
