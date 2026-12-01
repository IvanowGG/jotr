use assert_cmd::Command;
use predicates::prelude::*;
use std::fs;
use tempfile::TempDir;

fn jotr(dir: &TempDir) -> Command {
    let mut cmd = Command::cargo_bin("jotr").unwrap();
    cmd.env("JOTR_DIR", dir.path())
        .env_remove("VISUAL")
        .env_remove("EDITOR")
        .arg("--color")
        .arg("never");
    cmd
}

fn seeded() -> TempDir {
    let dir = tempfile::tempdir().unwrap();
    jotr(&dir)
        .args([
            "new",
            "Sprint",
            "planning",
            "-n",
            "work",
            "-t",
            "meeting,backend",
        ])
        .args(["-m", "Estimate the import pipeline"])
        .assert()
        .success();
    jotr(&dir)
        .args([
            "new",
            "Groceries",
            "-n",
            "home",
            "-m",
            "- [ ] eggs\n- [x] milk #shopping",
        ])
        .assert()
        .success();
    jotr(&dir)
        .args(["new", "Release checklist", "-n", "work", "-t", "release"])
        .assert()
        .success();
    dir
}

#[test]
fn help_has_examples() {
    let dir = tempfile::tempdir().unwrap();
    jotr(&dir)
        .arg("--help")
        .assert()
        .success()
        .stdout(predicate::str::contains("Examples:"))
        .stdout(predicate::str::contains("search"));
}

#[test]
fn new_writes_markdown_with_front_matter() {
    let dir = seeded();
    let text = fs::read_to_string(dir.path().join("work/sprint-planning.md")).unwrap();
    assert!(text.starts_with("---\ntitle: Sprint planning\ntags: [meeting, backend]\n"));
    assert!(text.contains("# Sprint planning\n\nEstimate the import pipeline\n"));
}

#[test]
fn new_reads_body_from_stdin() {
    let dir = tempfile::tempdir().unwrap();
    jotr(&dir)
        .args(["new", "From pipe", "-m", "-"])
        .write_stdin("piped #text")
        .assert()
        .success()
        .stdout(predicate::str::contains("created"));
    let text = fs::read_to_string(dir.path().join("from-pipe.md")).unwrap();
    assert!(text.contains("piped #text"));
}

#[test]
fn list_filters_and_json() {
    let dir = seeded();
    jotr(&dir)
        .args(["list", "-n", "work"])
        .assert()
        .success()
        .stdout(predicate::str::contains("Sprint planning"))
        .stdout(predicate::str::contains("Groceries").not());
    let out = jotr(&dir)
        .args(["list", "--tag", "#Shopping", "--json"])
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    let v: serde_json::Value = serde_json::from_slice(&out).unwrap();
    assert_eq!(v.as_array().unwrap().len(), 1);
    assert_eq!(v[0]["id"], "home/groceries");
    assert_eq!(v[0]["tags"], serde_json::json!(["shopping"]));
}

#[test]
fn search_is_fuzzy_and_shows_context() {
    let dir = seeded();
    jotr(&dir)
        .args(["search", "rel", "chk"])
        .assert()
        .success()
        .stdout(predicate::str::starts_with("Release checklist"));
    jotr(&dir)
        .args(["search", "import"])
        .assert()
        .success()
        .stdout(predicate::str::contains("↳ Estimate the import pipeline"));
    jotr(&dir)
        .args(["search", "kubernetes"])
        .assert()
        .success()
        .stdout(predicate::str::contains("No notes match"));
}

#[test]
fn show_highlights_and_raw() {
    let dir = seeded();
    jotr(&dir)
        .args(["show", "groceries"])
        .assert()
        .success()
        .stdout(predicate::str::contains("home/groceries"))
        .stdout(predicate::str::contains("□ eggs"))
        .stdout(predicate::str::contains("■ milk"));
    jotr(&dir)
        .args(["show", "home/groceries", "--raw"])
        .assert()
        .success()
        .stdout(predicate::str::starts_with("---\ntitle: Groceries"));
}

#[test]
fn ambiguous_and_missing_notes_fail() {
    let dir = seeded();
    jotr(&dir)
        .args(["show", "e"])
        .assert()
        .failure()
        .stderr(predicate::str::contains("matches several notes"));
    jotr(&dir)
        .args(["show", "nothing-here"])
        .assert()
        .failure()
        .stderr(predicate::str::contains("no note matches"));
}

#[test]
fn tags_and_notebooks() {
    let dir = seeded();
    jotr(&dir)
        .arg("tags")
        .assert()
        .success()
        .stdout(predicate::str::contains("#backend"))
        .stdout(predicate::str::contains("#shopping"));
    let out = jotr(&dir)
        .args(["notebooks", "--json"])
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    let v: serde_json::Value = serde_json::from_slice(&out).unwrap();
    assert_eq!(v["work"], 2);
    assert_eq!(v["home"], 1);
}

#[test]
fn delete_asks_and_move_relocates() {
    let dir = seeded();
    jotr(&dir)
        .args(["rm", "groceries"])
        .write_stdin("n\n")
        .assert()
        .success()
        .stdout(predicate::str::contains("cancelled"));
    assert!(dir.path().join("home/groceries.md").exists());
    jotr(&dir)
        .args(["mv", "groceries", "archive"])
        .assert()
        .success();
    assert!(dir.path().join("archive/groceries.md").exists());
    jotr(&dir)
        .args(["rm", "groceries", "--yes"])
        .assert()
        .success()
        .stdout(predicate::str::contains("deleted archive/groceries"));
    assert!(!dir.path().join("archive/groceries.md").exists());
}

#[test]
fn edit_runs_the_configured_editor() {
    let dir = seeded();
    // A non-existent editor gives a clear error instead of hanging.
    jotr(&dir)
        .env("EDITOR", "definitely-not-an-editor-xyz")
        .args(["edit", "sprint"])
        .assert()
        .failure()
        .stderr(predicate::str::contains("cannot start editor"));
}

#[test]
fn snapshot_renders_the_tui() {
    let dir = seeded();
    jotr(&dir)
        .args(["snapshot", "--plain", "--width", "100", "--height", "20"])
        .args(["--keys", "/groc<Enter>"])
        .assert()
        .success()
        .stdout(predicate::str::contains("Notes (1)"))
        .stdout(predicate::str::contains("Groceries"))
        .stdout(predicate::str::contains("search: groc"));
}

#[test]
fn invalid_notebook_is_rejected() {
    let dir = tempfile::tempdir().unwrap();
    jotr(&dir)
        .args(["new", "x", "-n", "../escape"])
        .assert()
        .failure()
        .stderr(predicate::str::contains("invalid notebook"));
}

#[test]
fn append_adds_lines() {
    let dir = seeded();
    jotr(&dir)
        .args(["append", "groceries", "-m", "- [ ] coffee"])
        .assert()
        .success()
        .stdout(predicate::str::contains("appended to home/groceries"));
    jotr(&dir)
        .args(["append", "groceries", "-m", "-"])
        .write_stdin("- [ ] tea\n")
        .assert()
        .success();
    let text = fs::read_to_string(dir.path().join("home/groceries.md")).unwrap();
    assert!(
        text.ends_with("#shopping\n- [ ] coffee\n- [ ] tea\n"),
        "{text}"
    );
}

#[test]
fn daily_note_is_created_and_logged() {
    let dir = tempfile::tempdir().unwrap();
    jotr(&dir)
        .args(["daily", "--date", "2026-12-01", "-m", "shipped the release"])
        .assert()
        .success()
        .stdout(predicate::str::contains("logged in journal/2026-12-01"));
    jotr(&dir)
        .args(["daily", "--date", "2026-12-01", "-m", "wrote the changelog"])
        .assert()
        .success();
    let path = dir.path().join("journal/2026-12-01.md");
    let text = fs::read_to_string(&path).unwrap();
    assert!(text.contains("title: 2026-12-01 Tuesday"), "{text}");
    assert!(text.contains("tags: [journal]"));
    assert_eq!(text.matches(" shipped the release").count(), 1);
    assert!(text.trim_end().ends_with("wrote the changelog"));
    jotr(&dir)
        .args(["daily", "--date", "2026-12-01", "--path"])
        .assert()
        .success()
        .stdout(predicate::str::contains("2026-12-01.md"));
    jotr(&dir)
        .args(["list", "-t", "journal"])
        .assert()
        .success()
        .stdout(predicate::str::contains("2026-12-01 Tuesday"));
}
