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
