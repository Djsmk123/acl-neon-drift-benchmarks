//! The artifact gate with a fake validator adapter: typed evidence, the logic-case count from
//! the contract, and publication of exactly the verified snapshot.
use std::{fs, path::PathBuf, process::Command};

fn dir(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("acl-gate-{}-{name}", std::process::id()));
    let _ = fs::remove_dir_all(&d);
    fs::create_dir_all(&d).unwrap();
    d
}

fn contract(root: &PathBuf, count: &str) -> PathBuf {
    let path = root.join("game.acl");
    fs::write(&path, format!("contract Game 0.1\nallow change lib/game.dart\nprotect pubspec.yaml\nrequire logic tests {count}\ntimeout 5\non violation reject\non success commit\n")).unwrap();
    path
}

/// Baseline and candidate trees; the candidate changes lib/game.dart (or `extra` too).
fn trees(root: &PathBuf, extra: Option<&str>) -> (PathBuf, PathBuf) {
    let (base, cand) = (root.join("base"), root.join("cand"));
    for d in [&base, &cand] {
        fs::create_dir_all(d.join("lib")).unwrap();
        fs::write(d.join("pubspec.yaml"), "name: game\n").unwrap();
    }
    fs::write(base.join("lib/game.dart"), "old").unwrap();
    fs::write(cand.join("lib/game.dart"), "new").unwrap();
    if let Some(path) = extra {
        fs::write(cand.join(path), "changed").unwrap();
    }
    (base, cand)
}

fn adapter(root: &PathBuf, body: &str) -> PathBuf {
    let path = root.join("adapter.sh");
    fs::write(&path, format!("#!/bin/sh\ncat > /dev/null\n{body}\n")).unwrap();
    Command::new("chmod").args(["+x", path.to_str().unwrap()]).status().unwrap();
    path
}

fn gate(contract: &PathBuf, base: &PathBuf, cand: &PathBuf, adapter: &PathBuf, dest: Option<&PathBuf>) -> (i32, serde_json::Value, String) {
    let mut args = vec!["gate".to_owned(), contract.display().to_string(), base.display().to_string(), cand.display().to_string(), "dart_logic".into(), adapter.display().to_string()];
    if let Some(dest) = dest {
        args.extend(["--commit".into(), dest.display().to_string()]);
    }
    let out = Command::new(env!("CARGO_BIN_EXE_acl")).args(&args).output().unwrap();
    let receipt = serde_json::from_slice(&out.stdout).unwrap_or(serde_json::Value::Null);
    (out.status.code().unwrap(), receipt, String::from_utf8_lossy(&out.stderr).into_owned())
}

const PASS3: &str = r#"echo '{"passed":true,"cases":[["PASS","01"],["PASS","02"],["PASS","03"]]}'"#;

#[test]
fn logic_case_count_comes_from_the_contract() {
    let root = dir("count");
    let c = contract(&root, "3");
    let out = Command::new(env!("CARGO_BIN_EXE_acl")).args(["check", c.to_str().unwrap()]).output().unwrap();
    assert_eq!(serde_json::from_slice::<serde_json::Value>(&out.stdout).unwrap()["logic_tests"], 3);
    for bad in ["0", "1001", "many"] {
        let c = contract(&root, bad);
        let out = Command::new(env!("CARGO_BIN_EXE_acl")).args(["check", c.to_str().unwrap()]).output().unwrap();
        assert!(String::from_utf8_lossy(&out.stderr).contains("invalid logic test count"), "{bad}");
    }
}

#[test]
fn verified_candidate_is_published() {
    let root = dir("publish");
    let (base, cand) = trees(&root, None);
    let dest = root.join("out");
    let (code, receipt, err) = gate(&contract(&root, "3"), &base, &cand, &adapter(&root, PASS3), Some(&dest));
    assert_eq!(code, 0, "{err}");
    assert_eq!(receipt["status"], "VERIFIED");
    assert_eq!(fs::read_to_string(dest.join("lib/game.dart")).unwrap(), "new");
}

#[test]
fn evidence_must_match_the_declared_count_and_verdict() {
    let root = dir("evidence");
    let (base, cand) = trees(&root, None);
    let c = contract(&root, "3");
    let dest = root.join("out");
    let two = adapter(&root, r#"echo '{"passed":true,"cases":[["PASS","01"],["PASS","02"]]}'"#);
    let (code, receipt, _) = gate(&c, &base, &cand, &two, Some(&dest));
    assert_eq!(code, 1);
    assert_eq!(receipt["violations"], serde_json::json!(["expected 3 passing logic cases"]));
    assert!(!dest.exists(), "a rejected candidate is never published");
    let failed = adapter(&root, r#"echo '{"passed":false}'"#);
    let (code, receipt, _) = gate(&c, &base, &cand, &failed, None);
    assert_eq!((code, receipt["violations"].clone()), (1, serde_json::json!(["dart_logic failed"])));
    let missing = adapter(&root, r#"echo '{"passed":true}'"#);
    let (code, _, err) = gate(&c, &base, &cand, &missing, None);
    assert_eq!(code, 2);
    assert!(err.contains("missing logic test evidence"), "{err}");
}

#[test]
fn unauthorized_change_is_rejected_before_validation() {
    let root = dir("unauthorized");
    let (base, cand) = trees(&root, Some("pubspec.yaml"));
    let marker = root.join("ran");
    let spy = adapter(&root, &format!("touch {}\n{PASS3}", marker.display()));
    let (code, receipt, _) = gate(&contract(&root, "3"), &base, &cand, &spy, None);
    assert_eq!(code, 1);
    assert_eq!(receipt["violations"], serde_json::json!(["unauthorized change: pubspec.yaml"]));
    assert!(!marker.exists(), "the validator is not run on an unauthorized candidate");
}

#[test]
fn only_the_verified_snapshot_is_published() {
    let root = dir("toctou");
    let (base, cand) = trees(&root, None);
    // The validator edits the candidate directory while it runs, then reports success.
    let tamper = adapter(&root, &format!("printf tampered > {}\n{PASS3}", cand.join("lib/game.dart").display()));
    let dest = root.join("out");
    let (code, _, err) = gate(&contract(&root, "3"), &base, &cand, &tamper, Some(&dest));
    assert_eq!(code, 0, "{err}");
    assert_eq!(fs::read_to_string(dest.join("lib/game.dart")).unwrap(), "new", "published bytes are the ones that were checked");
}
