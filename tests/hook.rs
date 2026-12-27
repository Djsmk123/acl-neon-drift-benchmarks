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

const COLLECTED: &str = "acl 0.2\ncontract Collected v1.0 {\n  output tests_failed Int\n  output tests_passed Int\n  allow write \"src/**\"\n  infer agent\n  budget attempts 3\n  budget calls 5\n  ensure exists file[\"src/sum.js\"]\n  ensure output.tests_failed == 0\n  ensure output.tests_passed >= 2\n}\n";

/// A project with a contract that needs outputs, a collector script outside the writable
/// paths, and src/sum.js written through the file tool.
fn collected_project(name: &str, collector: &str, sum: &str) -> PathBuf {
    let root = project(name);
    fs::write(root.join("contract.acl"), COLLECTED).unwrap();
    fs::write(root.join("input.json"), "{}").unwrap();
    fs::write(root.join("collect.sh"), collector).unwrap();
    let event = json!({"session_id": "c", "cwd": root, "tool_name": "Write", "tool_input": {"file_path": root.join("src/sum.js")}});
    assert_eq!(hook(&["pre", root.join("contract.acl").to_str().unwrap()], &event).0, 0);
    fs::create_dir_all(root.join("src")).unwrap();
    fs::write(root.join("src/sum.js"), sum).unwrap();
    root
}

fn collected_stop(root: &PathBuf, envs: &[(&str, &str)]) -> (i32, String, Value) {
    let mut child = Command::new(env!("CARGO_BIN_EXE_acl"))
        .args(["hook", "stop", root.join("contract.acl").to_str().unwrap(), root.join("input.json").to_str().unwrap(), "--collector", "sh collect.sh"])
        .env_remove("CLAUDE_PROJECT_DIR")
        .envs(envs.iter().copied())
        .stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped())
        .spawn().unwrap();
    child.stdin.take().unwrap().write_all(json!({"session_id": "c", "cwd": root}).to_string().as_bytes()).unwrap();
    let out = child.wait_with_output().unwrap();
    let record = fs::read_dir(root.join(".acl/records")).unwrap().map(|e| e.unwrap().path()).max().unwrap();
    (out.status.code().unwrap(), String::from_utf8_lossy(&out.stderr).into_owned(), serde_json::from_str(&fs::read_to_string(record).unwrap()).unwrap())
}

const RUN_TESTS: &str = "if grep -q 'a + b' src/sum.js; then echo '{\"tests_passed\":2,\"tests_failed\":0}'; else echo '{\"tests_passed\":1,\"tests_failed\":1}'; fi\n";

#[test]
fn collector_outputs_decide_the_contract() {
    let root = collected_project("collect-pass", RUN_TESTS, "export const sum = (a, b) => a + b;\n");
    let (code, note, record) = collected_stop(&root, &[]);
    assert_eq!(code, 0, "{note}");
    assert!(note.contains("VERIFIED"), "{note}");
    let collector = &record["observed"]["collector"];
    assert_eq!(collector["exit"], 0);
    assert_eq!(collector["program"], "sh collect.sh");
    assert_eq!(collector["program_sha256"].as_str().unwrap().len(), 64, "the script, not `sh`, is hashed");
    assert_eq!(record["proposals"][0]["output"], json!({"tests_passed": 2, "tests_failed": 0}));

    let root = collected_project("collect-fail", RUN_TESTS, "export const sum = (a, b) => a - b;\n");
    let (code, reason, _) = collected_stop(&root, &[]);
    assert_eq!(code, 2);
    assert!(reason.contains("ensure failed: output.tests_failed == 0"), "{reason}");
}

#[test]
fn collector_failures_fail_closed() {
    for (name, script, expect) in [
        ("collect-crash", "echo boom >&2; exit 3\n", "collector failed with exit Some(3): boom"),
        ("collect-garbage", "echo not json\n", "collector did not print one JSON object"),
        ("collect-schema", "echo '{\"tests_passed\":2,\"tests_failed\":0,\"extra\":1}'\n", "schema mismatch"),
    ] {
        let root = collected_project(name, script, "export const sum = (a, b) => a + b;\n");
        let (code, reason, _) = collected_stop(&root, &[]);
        assert_eq!(code, 2, "{name}");
        assert!(reason.contains(expect), "{name}: {reason}");
    }
    let root = collected_project("collect-timeout", "sleep 5; echo '{}'\n", "export const sum = (a, b) => a + b;\n");
    let started = std::time::Instant::now();
    let (code, reason, record) = collected_stop(&root, &[("ACL_COLLECTOR_TIMEOUT", "1")]);
    assert_eq!(code, 2);
    assert!(reason.contains("collector timed out after 1s"), "{reason}");
    assert!(started.elapsed().as_secs() < 5, "the collector was killed at the deadline");
    assert_eq!(record["observed"]["collector"]["timeout_seconds"], 1);
}

#[test]
fn collector_sees_the_changed_files() {
    let script = "printf '%s' \"$ACL_CHANGED_FILES\" > changed.txt; echo '{\"tests_passed\":2,\"tests_failed\":0}'\n";
    let root = collected_project("collect-env", script, "export const sum = (a, b) => a + b;\n");
    assert_eq!(collected_stop(&root, &[]).0, 0);
    assert_eq!(fs::read_to_string(root.join("changed.txt")).unwrap(), "src/sum.js");
}

#[test]
fn extra_skipped_directories_are_ignored() {
    let root = project("skip");
    let run = |args: &[&str], event: &Value| {
        let mut child = Command::new(env!("CARGO_BIN_EXE_acl")).arg("hook").args(args).env_remove("CLAUDE_PROJECT_DIR")
            .env("ACL_HOOK_SKIP", "target, build")
            .stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().unwrap();
        child.stdin.take().unwrap().write_all(event.to_string().as_bytes()).unwrap();
        let out = child.wait_with_output().unwrap();
        (out.status.code().unwrap(), String::from_utf8_lossy(&out.stderr).into_owned())
    };
    assert_eq!(run(&["start"], &json!({"session_id": "k", "cwd": root})).0, 0);
    fs::create_dir_all(root.join("target/debug")).unwrap();
    fs::write(root.join("target/debug/acl"), "binary").unwrap();
    fs::write(root.join("greeting.txt"), "Hello, Ada!").unwrap();
    let (code, note) = run(&["stop", CONTRACT, INPUT], &json!({"session_id": "k", "cwd": root}));
    assert_eq!(code, 0, "{note}");
    assert!(note.contains("changed outside the file tools: greeting.txt]"), "{note}");
}
