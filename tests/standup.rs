//! Projects and the standup.

mod support;

use support::Machine;

#[test]
fn notes_know_their_project() {
    let machine = Machine::with_notes();
    let api = machine.project("api");
    let inside = api.join("src");
    std::fs::create_dir(&inside).unwrap();

    machine.ok_in(&inside, &["add", "from a subfolder"]);
    machine.ok_in(&api, &["add", "--no-project", "private thought"]);
    machine.ok_in(&api, &["add", "-p", "web app", "about the other one"]);
    machine.ok(&["add", "outside"]);
    machine.ok_in(&machine.notes(), &["add", "in the notes repo"]);

    let list = machine.ok(&["list", "-p", "API"]);
    assert!(list.contains("from a subfolder @api"), "{list}");
    assert_eq!(list.lines().count(), 1, "{list}");
    assert!(machine.ok(&["list", "-p", "web-app"]).contains("other one"));
    assert_eq!(machine.ok(&["list"]).matches('@').count(), 2);

    machine.ok(&["config", "set", "--track-project", "false"]);
    machine.ok_in(&api, &["add", "tracking is off"]);
    assert!(!machine.ok(&["list"]).contains("tracking is off @"));
}

#[test]
fn worktrees_share_the_project_name() {
    let machine = Machine::with_notes();
    let api = machine.project("api");
    machine.git(&api, &["worktree", "add", "-q", "../api-hotfix"]);
    let worktree = machine.home.path().join("api-hotfix");
    assert!(
        machine
            .ok_in(&worktree, &["add", "hotfix"])
            .contains("@api")
    );
}

#[test]
fn standup_shows_work_commits_and_todos() {
    let machine = Machine::with_notes();
    let api = machine.project("api");
    machine.git(
        &api,
        &[
            "-c",
            "user.email=someone@example.com",
            "commit",
            "-q",
            "--allow-empty",
            "--author=Someone <someone@example.com>",
            "-m",
            "Not mine",
        ],
    );
    machine.ok_in(&api, &["add", "--on", "-3", "fixed the login timeout"]);
    machine.ok_in(&api, &["add", "-k", "til", "tokens expire at midnight"]);
    machine.ok(&["todo", "water the plants"]);
    machine.ok_in(&api, &["todo", "review billing PR"]);

    let standup = machine.ok_in(&api, &["standup"]);
    let position = |text: &str| {
        standup
            .find(text)
            .unwrap_or_else(|| panic!("{text}:\n{standup}"))
    };
    assert!(position("fixed the login timeout (api)") < position("Today"));
    assert!(position("Learned: tokens expire") < position("Speed up the build (api"));
    assert!(position("Open todos") < position("  2  review billing PR @api"));
    assert!(!standup.contains("Not mine"), "{standup}");

    let quiet = machine.ok_in(
        &api,
        &["standup", "--no-commits", "--since", "today", "-p", "api"],
    );
    for text in ["Speed up", "login timeout", "plants"] {
        assert!(!quiet.contains(text), "{text}:\n{quiet}");
    }
    assert!(
        !machine
            .ok_in(&api, &["standup", "-p", "web"])
            .contains("Speed up")
    );
}

#[test]
fn an_empty_standup_says_so() {
    let machine = Machine::with_notes();
    let standup = machine.ok(&["standup"]);
    assert!(
        standup.contains("Nothing logged") && standup.contains("No open todos"),
        "{standup}"
    );
}
