//! Byte-for-byte CLI regression tests. Goldens come from tests/golden/capture.py.
use serde_json::Value;
use std::{fs, path::Path, process::Command};

fn root() -> &'static Path {
    Path::new(env!("CARGO_MANIFEST_DIR"))
}

fn acl(args: &[&str]) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_acl"))
        .args(args)
        .current_dir(root())
        .output()
        .expect("run acl")
}

#[test]
fn cli_outputs_match_goldens() {
    let data = fs::read_to_string(root().join("tests/golden/cli.json")).unwrap();
    let cases: Vec<Value> = serde_json::from_str(&data).unwrap();
    assert!(!cases.is_empty());
    let mut failures = Vec::new();
    for case in &cases {
        let args: Vec<&str> = case["args"]
            .as_array()
            .unwrap()
            .iter()
            .map(|a| a.as_str().unwrap())
            .collect();
        let out = acl(&args);
        let same = out.status.code() == case["exit"].as_i64().map(|c| c as i32)
            && String::from_utf8_lossy(&out.stdout) == case["stdout"].as_str().unwrap()
            && String::from_utf8_lossy(&out.stderr) == case["stderr"].as_str().unwrap();
        if !same {
            failures.push(format!(
                "{args:?}: exit {:?}, stderr {}",
                out.status.code(),
                String::from_utf8_lossy(&out.stderr)
            ));
        }
    }
    assert!(failures.is_empty(), "{} of {} differ:\n{}", failures.len(), cases.len(), failures.join("\n"));
}

fn records(dir: &Path, found: &mut Vec<std::path::PathBuf>) {
    for entry in fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            records(&path, found);
        } else if path
            .file_name()
            .and_then(|n| n.to_str())
            .is_some_and(|n| n.starts_with("record-v") && n.ends_with(".json"))
        {
            found.push(path);
        }
    }
}

#[test]
fn committed_records_replay_to_identical_receipts() {
    let mut found = Vec::new();
    records(&root().join("benchmark/react/results"), &mut found);
    assert!(found.len() >= 42, "expected the committed benchmark records, found {}", found.len());
    for path in found {
        let record: Value = serde_json::from_str(&fs::read_to_string(&path).unwrap()).unwrap();
        let out = acl(&["verify", path.to_str().unwrap()]);
        assert!(matches!(out.status.code(), Some(0 | 1)), "{}: {}", path.display(), String::from_utf8_lossy(&out.stderr));
        let receipt: Value = serde_json::from_slice(&out.stdout).unwrap();
        assert_eq!(receipt, record["receipt"], "{}", path.display());
    }
}
