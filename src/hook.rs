//! Claude Code hooks that enforce a proposal contract on a live agent session.
//!
//! `acl hook pre CONTRACT` (PreToolUse on Write|Edit|MultiEdit|NotebookEdit) blocks a file
//! change whose path the contract does not allow, or that would exceed `budget calls`.
//! `acl hook stop CONTRACT INPUT [OUTPUT]` (Stop) turns the files the session changed into one
//! proposal, evaluates the contract and writes a replayable record. A failed check is sent
//! back to the agent (exit 2) until `budget attempts` stop checks have failed; then the session
//! may end and the last record stays FAILED.
//!
//! Hooks read Claude Code's JSON on stdin. Exit 0 allows; exit 2 blocks and its stderr is shown
//! to the agent. Session state lives in `<project>/.acl/`. Only tools that report a file path
//! are intercepted: shell commands that write files are outside this hook (see docs/HOOKS.md).
use crate::check::compile;
use crate::eval::evaluate;
use crate::{parse, path_ok, read, Result};
use serde_json::{json, Value};
use std::fs;
use std::path::{Path, PathBuf};

const FILE_TOOLS: [&str; 4] = ["Write", "Edit", "MultiEdit", "NotebookEdit"];

/// Outcome for Claude Code: allow (exit 0) or block with a reason for the agent (exit 2).
pub enum Decision {
    Allow(String),
    Block(String),
}

fn project_root(event: &Value) -> PathBuf {
    std::env::var("CLAUDE_PROJECT_DIR")
        .ok()
        .or_else(|| event["cwd"].as_str().map(String::from))
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."))
}

fn session_id(event: &Value) -> Result<String> {
    let id = event["session_id"].as_str().ok_or("hook input has no session_id")?;
    if id.is_empty() || !id.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'-' || c == b'_') {
        return Err("invalid session_id".into());
    }
    Ok(id.to_owned())
}

fn state_path(root: &Path, session: &str) -> PathBuf {
    root.join(".acl").join(format!("session-{session}.json"))
}

fn load_state(root: &Path, session: &str) -> Value {
    fs::read_to_string(state_path(root, session))
        .ok()
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_else(|| json!({"calls": 0, "files": [], "failed_stops": 0}))
}

fn save_state(root: &Path, session: &str, state: &Value) -> Result<()> {
    let path = state_path(root, session);
    fs::create_dir_all(path.parent().unwrap()).map_err(|e| e.to_string())?;
    fs::write(&path, state.to_string()).map_err(|e| e.to_string())
}

/// The project-relative path a tool call targets, if it is inside the project.
fn relative_target(root: &Path, event: &Value) -> Result<String> {
    let input = &event["tool_input"];
    let raw = input["file_path"]
        .as_str()
        .or_else(|| input["notebook_path"].as_str())
        .ok_or("tool call has no file path")?;
    let path = Path::new(raw);
    let absolute = if path.is_absolute() { path.to_path_buf() } else { root.join(path) };
    let rel = absolute
        .strip_prefix(root)
        .map_err(|_| format!("{raw} is outside the project"))?
        .to_str()
        .ok_or("non-UTF-8 path")?
        .to_owned();
    if !path_ok(&rel) {
        return Err(format!("{raw} is not a plain project-relative path"));
    }
    Ok(rel)
}

pub fn pre(contract_path: &str, event: &Value) -> Result<Decision> {
    let tool = event["tool_name"].as_str().unwrap_or("");
    if !FILE_TOOLS.contains(&tool) {
        return Ok(Decision::Allow(format!("{tool} is not a file tool")));
    }
    let contract = compile(&read(contract_path)?)?;
    let root = project_root(event);
    let session = session_id(event)?;
    let rel = match relative_target(&root, event) {
        Ok(rel) => rel,
        Err(reason) => return Ok(Decision::Block(format!("ACL contract {}: {reason}", contract.name))),
    };
    if !contract.writable(&rel) {
        return Ok(Decision::Block(format!(
            "ACL contract {}: writing {rel} is not allowed. Allowed: {}",
            contract.name,
            contract.rules.iter().map(|r| format!("{} {}", r.mode.name(), r.pattern)).collect::<Vec<_>>().join(", ")
        )));
    }
    let mut state = load_state(&root, &session);
    let calls = state["calls"].as_u64().unwrap_or(0) as usize;
    if calls >= contract.calls {
        return Ok(Decision::Block(format!(
            "ACL contract {}: call budget exhausted ({} of {} file changes used)",
            contract.name, calls, contract.calls
        )));
    }
    state["calls"] = json!(calls + 1);
    let files = state["files"].as_array_mut().unwrap();
    if !files.iter().any(|f| f == rel.as_str()) {
        files.push(json!(rel));
    }
    save_state(&root, &session, &state)?;
    Ok(Decision::Allow(format!("{rel}: call {} of {}", calls + 1, contract.calls)))
}

pub fn stop(contract_path: &str, input_path: &str, output_path: Option<&str>, event: &Value) -> Result<Decision> {
    let source = read(contract_path)?;
    let contract = compile(&source)?;
    let root = project_root(event);
    let session = session_id(event)?;
    let mut state = load_state(&root, &session);
    let input = parse(&read(input_path)?)?;
    let output = match output_path {
        Some(path) => parse(&read(path)?)?,
        None if contract.output.is_empty() => json!({}),
        None => return Err("contract declares outputs; pass an OUTPUT json file to `acl hook stop`".into()),
    };
    // One proposal: each changed file once, with its current contents, in first-touch order.
    let mut writes = Vec::new();
    for rel in state["files"].as_array().cloned().unwrap_or_default() {
        let rel = rel.as_str().unwrap_or_default();
        if let Ok(content) = fs::read_to_string(root.join(rel)) {
            writes.push(json!({"path": rel, "content": content}));
        }
    }
    let proposals = json!([{"output": output, "writes": writes}]);
    let receipt = evaluate(&contract, &source, &input, &proposals)?;
    let record = json!({"version":1,"source":source,"input":input,"proposals":proposals,"receipt":receipt});
    let failed_stops = state["failed_stops"].as_u64().unwrap_or(0) as usize;
    let attempt = failed_stops + 1;
    let records = root.join(".acl").join("records");
    fs::create_dir_all(&records).map_err(|e| e.to_string())?;
    let record_path = records.join(format!("{session}-{attempt}.json"));
    fs::write(&record_path, record.to_string()).map_err(|e| e.to_string())?;
    if receipt["status"] == "VERIFIED" {
        return Ok(Decision::Allow(format!("ACL contract {}: VERIFIED ({})", contract.name, record_path.display())));
    }
    let reason = receipt["trace"][0]["rollback"].as_str().unwrap_or("contract failed").to_owned();
    state["failed_stops"] = json!(attempt);
    save_state(&root, &session, &state)?;
    if attempt >= contract.attempts {
        return Ok(Decision::Allow(format!(
            "ACL contract {}: FAILED after {attempt} attempt(s): {reason}. Record: {}",
            contract.name,
            record_path.display()
        )));
    }
    Ok(Decision::Block(format!(
        "ACL contract {}: {reason}. Fix this before finishing (attempt {attempt} of {}).",
        contract.name, contract.attempts
    )))
}
