//! `acl hook pre|stop` driven with simulated Claude Code hook events.
use serde_json::{json, Value};
use std::{fs, io::Write, path::PathBuf, process::{Command, Stdio}};

const CONTRACT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/examples/hook/contract.acl");
const INPUT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/examples/hook/input.json");

fn project(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("acl-hook-{}-{name}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn hook(args: &[&str], event: &Value) -> (i32, String) {
    let mut child = Command::new(env!("CARGO_BIN_EXE_acl"))
        .arg("hook").args(args)
        .env_remove("CLAUDE_PROJECT_DIR")
        .stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped())
        .spawn().unwrap();
    child.stdin.take().unwrap().write_all(event.to_string().as_bytes()).unwrap();
    let out = child.wait_with_output().unwrap();
    (out.status.code().unwrap(), String::from_utf8_lossy(&out.stderr).into_owned())
}

fn pre(root: &PathBuf, session: &str, tool: &str, path: &str) -> (i32, String) {
    let file = if path.starts_with('/') { path.to_owned() } else { root.join(path).display().to_string() };
    hook(&["pre", CONTRACT], &json!({"session_id": session, "cwd": root, "hook_event_name": "PreToolUse",
        "tool_name": tool, "tool_input": {"file_path": file, "content": "x"}}))
}

fn stop(root: &PathBuf, session: &str) -> (i32, String) {
    hook(&["stop", CONTRACT, INPUT], &json!({"session_id": session, "cwd": root, "hook_event_name": "Stop", "stop_hook_active": false}))
}

#[test]
fn pre_tool_use_enforces_paths() {
    let root = project("paths");
    assert_eq!(pre(&root, "s1", "Write", "greeting.txt").0, 0);
    let (code, reason) = pre(&root, "s1", "Write", "src/app.js");
    assert_eq!(code, 2);
    assert!(reason.contains("writing src/app.js is not allowed"), "{reason}");
    let (code, reason) = pre(&root, "s1", "Edit", "notes/private/key.txt");
    assert_eq!(code, 2, "{reason}");
    let (code, reason) = pre(&root, "s1", "Write", "/etc/hosts");
    assert_eq!(code, 2);
    assert!(reason.contains("outside the project"), "{reason}");
    assert_eq!(pre(&root, "s1", "Write", "notes/todo.md").0, 0);
    // Tools without a file path are not intercepted.
    assert_eq!(hook(&["pre", CONTRACT], &json!({"session_id": "s1", "cwd": root, "tool_name": "Bash", "tool_input": {"command": "ls"}})).0, 0);
}

#[test]
fn pre_tool_use_enforces_call_budget() {
    let root = project("budget");
    for _ in 0..3 {
        assert_eq!(pre(&root, "s2", "Edit", "greeting.txt").0, 0);
    }
    let (code, reason) = pre(&root, "s2", "Edit", "greeting.txt");
    assert_eq!(code, 2);
    assert!(reason.contains("call budget exhausted (3 of 3"), "{reason}");
    // Budgets are per session.
    assert_eq!(pre(&root, "other", "Edit", "greeting.txt").0, 0);
}

#[test]
fn stop_sends_failures_back_until_attempts_run_out() {
    let root = project("stop");
    let (code, reason) = stop(&root, "s3");
    assert_eq!(code, 2, "{reason}");
    assert!(reason.contains("ensure failed: exists file[\"greeting.txt\"]") && reason.contains("attempt 1 of 2"), "{reason}");
    assert_eq!(pre(&root, "s3", "Write", "greeting.txt").0, 0);
    fs::write(root.join("greeting.txt"), "Hello, Grace!").unwrap();
    let (code, reason) = stop(&root, "s3");
    assert_eq!(code, 0, "attempts exhausted: the session may end");
    assert!(reason.contains("FAILED after 2 attempt(s)"), "{reason}");
}

#[test]
fn stop_verifies_and_records_a_replayable_receipt() {
    let root = project("verified");
    assert_eq!(pre(&root, "s4", "Write", "greeting.txt").0, 0);
    fs::write(root.join("greeting.txt"), "Hello, Ada!").unwrap();
    assert_eq!(pre(&root, "s4", "Write", "notes/todo.md").0, 0);
    fs::create_dir_all(root.join("notes")).unwrap();
    fs::write(root.join("notes/todo.md"), "ship it").unwrap();
    let (code, note) = stop(&root, "s4");
    assert_eq!(code, 0, "{note}");
    assert!(note.contains("VERIFIED"), "{note}");
    let record = root.join(".acl/records/s4-1.json");
    let data: Value = serde_json::from_str(&fs::read_to_string(&record).unwrap()).unwrap();
    assert_eq!(data["proposals"][0]["writes"].as_array().unwrap().len(), 2);
    let out = Command::new(env!("CARGO_BIN_EXE_acl")).args(["verify", record.to_str().unwrap()]).output().unwrap();
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
}

#[test]
fn invariant_violation_is_reported_at_stop() {
    let root = project("invariant");
    assert_eq!(pre(&root, "s5", "Write", "greeting.txt").0, 0);
    fs::write(root.join("greeting.txt"), "Hello, Ada!").unwrap();
    assert_eq!(pre(&root, "s5", "Write", "notes/todo.md").0, 0);
    fs::create_dir_all(root.join("notes")).unwrap();
    fs::write(root.join("notes/todo.md"), "secret").unwrap();
    let (code, reason) = stop(&root, "s5");
    assert_eq!(code, 2);
    assert!(reason.contains("invariant failed: file[\"notes/todo.md\"] != \"secret\""), "{reason}");
}

fn start(root: &PathBuf, session: &str) -> (i32, String) {
    hook(&["start"], &json!({"session_id": session, "cwd": root, "hook_event_name": "SessionStart", "source": "startup"}))
}

fn record(root: &PathBuf, name: &str) -> Value {
    serde_json::from_str(&fs::read_to_string(root.join(".acl/records").join(name)).unwrap()).unwrap()
}

#[test]
fn shell_write_to_a_forbidden_path_fails() {
    let root = project("shell-forbidden");
    fs::write(root.join("README.md"), "existing").unwrap();
    assert_eq!(start(&root, "b1").0, 0);
    assert_eq!(pre(&root, "b1", "Write", "greeting.txt").0, 0);
    fs::write(root.join("greeting.txt"), "Hello, Ada!").unwrap();
    // A shell command writes a file the PreToolUse hook never saw.
    fs::create_dir_all(root.join("src")).unwrap();
    fs::write(root.join("src/hack.js"), "evil()").unwrap();
    let (code, reason) = stop(&root, "b1");
    assert_eq!(code, 2, "{reason}");
    assert!(reason.contains("unauthorized write src/hack.js"), "{reason}");
    assert!(reason.contains("changed outside the file tools: src/hack.js"), "{reason}");
    let data = record(&root, "b1-1.json");
    assert_eq!(data["observed"]["outside_file_tools"], json!(["src/hack.js"]));
    // README.md was unchanged, so it is not part of the proposal.
    let paths: Vec<_> = data["proposals"][0]["writes"].as_array().unwrap().iter().map(|w| w["path"].clone()).collect();
    assert_eq!(paths, vec![json!("greeting.txt"), json!("src/hack.js")]);
}

#[test]
fn shell_write_to_an_allowed_path_is_checked_like_any_write() {
    let root = project("shell-allowed");
    assert_eq!(start(&root, "b2").0, 0);
    fs::write(root.join("greeting.txt"), "Hello, Ada!").unwrap();
    let (code, note) = stop(&root, "b2");
    assert_eq!(code, 0, "{note}");
    assert!(note.contains("VERIFIED") && note.contains("changed outside the file tools: greeting.txt"), "{note}");
    let out = Command::new(env!("CARGO_BIN_EXE_acl")).args(["verify", root.join(".acl/records/b2-1.json").to_str().unwrap()]).output().unwrap();
    assert!(out.status.success(), "record replays: {}", String::from_utf8_lossy(&out.stderr));
}

#[test]
fn deleting_a_file_the_contract_does_not_allow_fails() {
    let root = project("shell-delete");
    fs::write(root.join("README.md"), "existing").unwrap();
    assert_eq!(start(&root, "b3").0, 0);
    fs::remove_file(root.join("README.md")).unwrap();
    assert_eq!(pre(&root, "b3", "Write", "greeting.txt").0, 0);
    fs::write(root.join("greeting.txt"), "Hello, Ada!").unwrap();
    let (code, reason) = stop(&root, "b3");
    assert_eq!(code, 2);
    assert!(reason.contains("deleted README.md, which the contract does not allow changing"), "{reason}");
    assert_eq!(record(&root, "b3-1.json")["receipt"]["status"], "VERIFIED", "the contract itself passed; the deletion failed the check");
}

#[test]
fn shell_writes_count_against_the_call_budget() {
    let root = project("shell-budget");
    assert_eq!(start(&root, "b4").0, 0);
    fs::write(root.join("greeting.txt"), "Hello, Ada!").unwrap();
    fs::create_dir_all(root.join("notes")).unwrap();
    for name in ["a.md", "b.md", "c.md"] {
        fs::write(root.join("notes").join(name), "x").unwrap();
    }
    let (code, reason) = stop(&root, "b4");
    assert_eq!(code, 2);
    assert!(reason.contains("call budget exhausted"), "{reason}");
}

#[test]
fn resumed_session_keeps_its_baseline_and_missing_baseline_is_reported() {
    let root = project("shell-resume");
    assert_eq!(start(&root, "b5").0, 0);
    fs::write(root.join("greeting.txt"), "Hello, Ada!").unwrap();
    let (_, note) = start(&root, "b5");
    assert!(note.contains("baseline kept"), "{note}");
    let (code, note) = stop(&root, "b5");
    assert_eq!(code, 0);
    assert!(note.contains("changed outside the file tools: greeting.txt"), "a resumed start must not hide earlier changes: {note}");
    // A session that never ran `hook start` says what it could not check.
    assert_eq!(pre(&root, "nobase", "Write", "greeting.txt").0, 0);
    let (_, note) = stop(&root, "nobase");
    assert!(note.contains("no session baseline"), "{note}");
}
