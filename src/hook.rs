//! Claude Code hooks that enforce a proposal contract on a live agent session.
//!
//! `acl hook pre CONTRACT` (PreToolUse on Write|Edit|MultiEdit|NotebookEdit) blocks a file
//! change whose path the contract does not allow, or that would exceed `budget calls`.
//! `acl hook stop CONTRACT INPUT [OUTPUT]` (Stop) turns the files the session changed into one
//! proposal, evaluates the contract and writes a replayable record. A failed check is sent
//! back to the agent (exit 2) until `budget attempts` stop checks have failed; then the session
//! may end and the last record stays FAILED.
//!
//! `acl hook start` (SessionStart) records a hash of every project file. With that baseline,
//! the Stop check sees every change however it was made: files changed outside the file tools
//! (for example by a shell command) join the proposal, so the contract's permissions and call
//! budget apply to them too, and deleting a file the contract does not allow fails the check.
//!
//! Hooks read Claude Code's JSON on stdin. Exit 0 allows; exit 2 blocks and its stderr is shown
//! to the agent. Session state lives in `<project>/.acl/` (see docs/HOOKS.md).
use crate::check::compile;
use crate::eval::evaluate;
use crate::{parse, path_ok, read, Result};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

const FILE_TOOLS: [&str; 4] = ["Write", "Edit", "MultiEdit", "NotebookEdit"];
/// Directories never included in a project snapshot, at any depth. `ACL_HOOK_SKIP` adds more
/// (comma-separated names, for example `target`); set it the same for start and stop.
const SKIPPED_DIRS: [&str; 3] = [".git", ".acl", "node_modules"];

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

fn baseline_path(root: &Path, session: &str) -> PathBuf {
    root.join(".acl").join(format!("baseline-{session}.json"))
}

/// SHA-256 of every regular file under `root`, by project-relative path. Symlinks are not
/// followed; skipped directories are left out.
fn snapshot(root: &Path) -> Result<BTreeMap<String, String>> {
    fn visit(dir: &Path, root: &Path, out: &mut BTreeMap<String, String>) -> Result<()> {
        for entry in fs::read_dir(dir).map_err(|e| format!("{}: {e}", dir.display()))? {
            let entry = entry.map_err(|e| e.to_string())?;
            let path = entry.path();
            let kind = entry.file_type().map_err(|e| e.to_string())?;
            let name = entry.file_name();
            if kind.is_dir() {
                let extra = std::env::var("ACL_HOOK_SKIP").unwrap_or_default();
                let skipped = SKIPPED_DIRS.iter().copied().chain(extra.split(',').map(str::trim).filter(|d| !d.is_empty()));
                if !skipped.into_iter().any(|skip| name == skip) {
                    visit(&path, root, out)?;
                }
            } else if kind.is_file() {
                let rel = path.strip_prefix(root).unwrap().to_string_lossy().replace('\\', "/");
                let bytes = fs::read(&path).map_err(|e| format!("{rel}: {e}"))?;
                out.insert(rel, format!("{:x}", Sha256::digest(&bytes)));
            }
        }
        Ok(())
    }
    let mut out = BTreeMap::new();
    visit(root, root, &mut out)?;
    Ok(out)
}

pub fn start(event: &Value) -> Result<Decision> {
    let root = project_root(event);
    let session = session_id(event)?;
    let path = baseline_path(&root, &session);
    if path.exists() {
        // A resumed or cleared session keeps the baseline from its real start.
        return Ok(Decision::Allow(format!("ACL baseline kept: {}", path.display())));
    }
    let files = snapshot(&root)?;
    fs::create_dir_all(path.parent().unwrap()).map_err(|e| e.to_string())?;
    fs::write(&path, json!(files).to_string()).map_err(|e| e.to_string())?;
    Ok(Decision::Allow(format!("ACL baseline: {} files", files.len())))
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

/// Where the contract's outputs come from at Stop. The agent never supplies them.
pub enum Outputs<'a> {
    /// The contract declares no outputs.
    None,
    /// A JSON file written by something the agent cannot influence.
    File(&'a str),
    /// A trusted program run with `sh -c` in the project root after the agent stops. It must
    /// print one JSON object on stdout within `ACL_COLLECTOR_TIMEOUT` seconds (default 600).
    /// `ACL_CHANGED_FILES` lists the proposal's files, one per line.
    Collector(&'a str),
}

/// Run a collector; returns its JSON object and a description of the run for the record.
fn collect(root: &Path, program: &str, changed: &[String]) -> std::result::Result<(Value, Value), (String, Value)> {
    use std::io::Read as _;
    use std::process::{Command, Stdio};
    use std::time::{Duration, Instant};
    let timeout = std::env::var("ACL_COLLECTOR_TIMEOUT").ok().and_then(|v| v.parse().ok()).unwrap_or(600u64);
    // Identity: the first word of the command that names a file (`sh /abs/collect.sh` hashes
    // the script, not `sh`), absolute or relative to the project root.
    let script = program
        .split_whitespace()
        .map(|word| word.trim_matches(|c| c == '\'' || c == '"'))
        .map(|word| root.join(word))
        .find(|path| path.is_file());
    let identity = script.as_ref().and_then(|path| fs::read(path).ok()).map(|bytes| format!("{:x}", Sha256::digest(&bytes)));
    let mut meta = json!({"program": program, "program_file": script.map(|p| p.display().to_string()), "program_sha256": identity, "timeout_seconds": timeout});
    let started = Instant::now();
    let mut command = Command::new("sh");
    // Own process group, so a timeout kills everything the collector started (a test runner, a
    // server) and the output pipes close.
    #[cfg(unix)]
    std::os::unix::process::CommandExt::process_group(&mut command, 0);
    let mut child = match command
        .args(["-c", program])
        .current_dir(root)
        .env("ACL_CHANGED_FILES", changed.join("\n"))
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
    {
        Ok(child) => child,
        Err(e) => return Err((format!("collector could not start: {e}"), meta)),
    };
    let mut out_pipe = child.stdout.take().unwrap();
    let mut err_pipe = child.stderr.take().unwrap();
    let out_reader = std::thread::spawn(move || { let mut s = String::new(); let _ = out_pipe.read_to_string(&mut s); s });
    let err_reader = std::thread::spawn(move || { let mut s = String::new(); let _ = err_pipe.read_to_string(&mut s); s });
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break Some(status),
            Ok(None) if started.elapsed() > Duration::from_secs(timeout) => {
                #[cfg(unix)]
                let _ = Command::new("kill").args(["-KILL", &format!("-{}", child.id())]).status();
                let _ = child.kill();
                let _ = child.wait();
                break None;
            }
            Ok(None) => std::thread::sleep(Duration::from_millis(50)),
            Err(e) => return Err((format!("collector wait failed: {e}"), meta)),
        }
    };
    let (stdout, stderr) = (out_reader.join().unwrap_or_default(), err_reader.join().unwrap_or_default());
    let tail = |text: &str| text.chars().rev().take(600).collect::<Vec<_>>().into_iter().rev().collect::<String>();
    meta["seconds"] = json!((started.elapsed().as_millis() as f64 / 1000.0));
    meta["stdout"] = json!(tail(&stdout));
    meta["stderr"] = json!(tail(&stderr));
    let Some(status) = status else {
        return Err((format!("collector timed out after {timeout}s"), meta));
    };
    meta["exit"] = json!(status.code());
    if !status.success() {
        return Err((format!("collector failed with exit {:?}: {}", status.code(), tail(stderr.trim()).lines().last().unwrap_or("")), meta));
    }
    match serde_json::from_str::<Value>(stdout.trim()) {
        Ok(value) if value.is_object() => Ok((value, meta)),
        _ => Err(("collector did not print one JSON object".into(), meta)),
    }
}

pub fn stop(contract_path: &str, input_path: &str, outputs: Outputs, event: &Value) -> Result<Decision> {
    let source = read(contract_path)?;
    let contract = compile(&source)?;
    let root = project_root(event);
    let session = session_id(event)?;
    let mut state = load_state(&root, &session);
    let input = parse(&read(input_path)?)?;
    // Files the file tools changed, in first-touch order.
    let tracked: Vec<String> = state["files"]
        .as_array()
        .cloned()
        .unwrap_or_default()
        .iter()
        .filter_map(|f| f.as_str().map(String::from))
        .collect();
    let mut paths = tracked.clone();
    let mut outside = Vec::new();
    let mut deleted = Vec::new();
    let mut problems = Vec::new();
    // With a baseline, every change on disk counts, however it was made.
    let baseline: Option<BTreeMap<String, String>> = fs::read_to_string(baseline_path(&root, &session))
        .ok()
        .and_then(|text| serde_json::from_str(&text).ok());
    if let Some(before) = &baseline {
        let now = snapshot(&root)?;
        for (rel, hash) in &now {
            if before.get(rel) != Some(hash) && !tracked.contains(rel) {
                outside.push(rel.clone());
                paths.push(rel.clone());
            }
        }
        for rel in before.keys().filter(|rel| !now.contains_key(*rel)) {
            deleted.push(rel.clone());
            if !contract.writable(rel) {
                problems.push(format!("deleted {rel}, which the contract does not allow changing"));
            }
        }
    }
    // One proposal: each changed file once, with its current contents.
    let mut writes = Vec::new();
    for rel in &paths {
        match fs::read(root.join(rel)) {
            Ok(bytes) => match String::from_utf8(bytes) {
                Ok(content) => writes.push(json!({"path": rel, "content": content})),
                Err(_) => problems.push(format!("{rel} is not UTF-8 text")),
            },
            Err(_) => {} // removed again after being written
        }
    }
    let mut collector = Value::Null;
    let output = match outputs {
        Outputs::File(path) => parse(&read(path)?)?,
        Outputs::None if contract.output.is_empty() => json!({}),
        Outputs::None => return Err("contract declares outputs; pass OUTPUT or --collector PROGRAM to `acl hook stop`".into()),
        Outputs::Collector(program) => match collect(&root, program, &paths) {
            Ok((value, meta)) => {
                collector = meta;
                value
            }
            Err((problem, meta)) => {
                collector = meta;
                problems.push(problem);
                json!({})
            }
        },
    };
    let proposals = json!([{"output": output, "writes": writes}]);
    let receipt = evaluate(&contract, &source, &input, &proposals)?;
    let observed = json!({"baseline": baseline.is_some(), "outside_file_tools": outside, "deleted": deleted, "problems": problems, "collector": collector});
    let record = json!({"version":1,"source":source,"input":input,"proposals":proposals,"receipt":receipt,"observed":observed});
    let failed_stops = state["failed_stops"].as_u64().unwrap_or(0) as usize;
    let attempt = failed_stops + 1;
    let records = root.join(".acl").join("records");
    fs::create_dir_all(&records).map_err(|e| e.to_string())?;
    let record_path = records.join(format!("{session}-{attempt}.json"));
    fs::write(&record_path, record.to_string()).map_err(|e| e.to_string())?;
    let mut notes = Vec::new();
    if baseline.is_none() {
        notes.push("no session baseline, so changes made outside the file tools were not checked".to_owned());
    } else if !outside.is_empty() {
        notes.push(format!("changed outside the file tools: {}", outside.join(", ")));
    }
    let suffix = if notes.is_empty() { String::new() } else { format!(" [{}]", notes.join("; ")) };
    if receipt["status"] == "VERIFIED" && problems.is_empty() {
        return Ok(Decision::Allow(format!("ACL contract {}: VERIFIED ({}){suffix}", contract.name, record_path.display())));
    }
    let reason = problems
        .first()
        .cloned()
        .or_else(|| receipt["trace"][0]["rollback"].as_str().map(String::from))
        .unwrap_or_else(|| "contract failed".into())
        + &suffix;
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
