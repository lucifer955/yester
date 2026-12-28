//! Two computers sharing notes through a remote.

mod support;

use support::{Machine, bare_remote};
use tempfile::TempDir;

/// Two machines that are set up with the same, empty remote.
fn laptop_and_desktop(shared: &TempDir) -> (Machine, Machine) {
    let remote = bare_remote(&shared.path().join("remote.git"));
    let machine = || {
        let machine = Machine::new();
        let notes = machine.notes();
        machine.ok(&[
            "setup",
            "--path",
            notes.to_str().unwrap(),
            "--remote",
            &remote,
        ]);
        machine
    };
    (machine(), machine())
}

#[test]
fn notes_from_both_machines_are_combined() {
    let shared = TempDir::new().unwrap();
    let (laptop, desktop) = laptop_and_desktop(&shared);

    laptop.ok(&["add", "from laptop"]);
    laptop.ok(&["todo", "renew passport"]);
    laptop.ok(&["sync"]);
    desktop.ok(&["sync"]);

    // Both change the same day before syncing again.
    laptop.ok(&["done", "passport"]);
    desktop.ok(&["add", "from desktop"]);
    laptop.ok(&["sync"]);
    desktop.ok(&["sync"]);
    laptop.ok(&["sync"]);

    for machine in [&laptop, &desktop] {
        let today = machine.ok(&["today"]);
        for text in ["from laptop", "from desktop", "renew passport"] {
            assert_eq!(today.matches(text).count(), 1, "{text}:\n{today}");
        }
        assert!(machine.ok(&["todo"]).contains("No open todos"));
    }
}

#[test]
fn a_new_machine_downloads_existing_notes() {
    let shared = TempDir::new().unwrap();
    let (laptop, _) = laptop_and_desktop(&shared);
    laptop.ok(&["add", "from laptop"]);
    laptop.ok(&["sync"]);

    let remote = shared.path().join("remote.git");
    let phone = Machine::new();
    let notes = phone.notes();
    let out = phone.ok(&[
        "setup",
        "--path",
        notes.to_str().unwrap(),
        "--remote",
        remote.to_str().unwrap(),
    ]);
    assert!(out.contains("Downloaded your notes"), "{out}");
    assert!(phone.ok(&[]).contains("from laptop"));
}

#[test]
fn a_conflict_leaves_the_notes_usable() {
    let shared = TempDir::new().unwrap();
    let (laptop, desktop) = laptop_and_desktop(&shared);

    // Only *.md files merge by themselves.
    for (machine, text) in [(&laptop, "a"), (&desktop, "b")] {
        std::fs::write(machine.notes().join("other.txt"), text).unwrap();
    }
    laptop.ok(&["sync"]);
    let error = desktop.fails(&["sync"]);
    assert!(error.contains("Nothing was lost"), "{error}");
    desktop.ok(&["add", "still working"]);
    assert!(desktop.ok(&["today"]).contains("still working"));
}

#[test]
fn an_unreachable_remote_is_reported_but_notes_are_saved() {
    let shared = TempDir::new().unwrap();
    let (laptop, _) = laptop_and_desktop(&shared);
    laptop.ok(&["config", "set", "--auto-push", "true"]);
    std::fs::remove_dir_all(shared.path().join("remote.git")).unwrap();

    let output = laptop.yester(&["add", "written on a plane"]);
    assert!(output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("not synced"));
    assert!(laptop.ok(&["today"]).contains("written on a plane"));
    let error = laptop.fails(&["sync"]);
    assert!(!error.contains("same lines"), "{error}");
}
