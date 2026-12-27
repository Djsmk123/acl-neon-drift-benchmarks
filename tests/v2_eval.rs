//! Run-time behaviour of acl 0.2 contracts and of update validation across versions.
use serde_json::{json, Value};
use std::{fs, path::PathBuf, process::Command};

fn tmp(name: &str, body: &str) -> PathBuf {
    // One directory per test: tests run in parallel and reuse file names.
    let test = std::thread::current().name().unwrap_or("main").replace("::", "-");
    let dir = std::env::temp_dir().join(format!("acl-v2-eval-{}-{test}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    let path = dir.join(name);
    fs::write(&path, body).unwrap();
    path
}

fn acl(args: &[&str]) -> (i32, String, String) {
    let out = Command::new(env!("CARGO_BIN_EXE_acl")).args(args).output().unwrap();
    (out.status.code().unwrap(), String::from_utf8_lossy(&out.stdout).into(), String::from_utf8_lossy(&out.stderr).into())
}

const HEAD: &str = "contract T v1.0 {\n  input name String\n  output message String\n  allow write \"out/a.txt\"\n  allow write \"out/b.txt\"\n  infer t\n  budget attempts 1\n  budget calls 2\n";

/// Runs `body` as both an acl 0.1 and an acl 0.2 contract; returns (0.1 status, 0.2 status, 0.2 trace).
fn run(name: &str, body: &str, writes: Value) -> (String, String, Value) {
    let input = tmp("input.json", r#"{"name":"Ada"}"#);
    let proposals = tmp(&format!("{name}.json"), &json!([{"output":{"message":"Ada"},"writes":writes}]).to_string());
    let mut statuses = Vec::new();
    let mut trace = Value::Null;
    for (tag, prefix) in [("v1", ""), ("v2", "acl 0.2\n")] {
        let contract = tmp(&format!("{name}-{tag}.acl"), &format!("{prefix}{HEAD}{body}}}\n"));
        let (code, stdout, stderr) = acl(&["run", contract.to_str().unwrap(), input.to_str().unwrap(), proposals.to_str().unwrap()]);
        assert!(code == 0 || code == 1, "{name} {tag}: {stderr}");
        let record: Value = serde_json::from_str(&stdout).unwrap();
        statuses.push(record["receipt"]["status"].as_str().unwrap().to_owned());
        trace = record["receipt"]["trace"].clone();
        let saved = tmp(&format!("{name}-{tag}.record.json"), &stdout);
        let (replay, _, err) = acl(&["verify", saved.to_str().unwrap()]);
        assert!(replay == 0 || replay == 1, "{name} {tag} replay: {err}");
    }
    (statuses[0].clone(), statuses[1].clone(), trace)
}

#[test]
fn file_invariant_is_satisfiable_in_v2() {
    let body = "  invariant file[\"out/a.txt\"] != \"secret\"\n  ensure output.message == input.name\n";
    let (v1, v2, _) = run("invariant", body, json!([{"path":"out/a.txt","content":"Ada"}]));
    assert_eq!((v1.as_str(), v2.as_str()), ("FAILED", "VERIFIED"));
    let (_, v2, trace) = run("invariant-secret", body, json!([{"path":"out/a.txt","content":"secret"}]));
    assert_eq!(v2, "FAILED");
    assert_eq!(trace[0]["rollback"], "invariant failed: file[\"out/a.txt\"] != \"secret\"");
}

#[test]
fn ne_on_missing_file_holds_in_v2() {
    let body = "  ensure file[\"out/b.txt\"] != \"x\"\n  ensure output.message == input.name\n";
    let (v1, v2, _) = run("ne-missing", body, json!([]));
    assert_eq!((v1.as_str(), v2.as_str()), ("FAILED", "VERIFIED"));
}

#[test]
fn exists_and_absent() {
    let body = "  ensure exists file[\"out/a.txt\"]\n  ensure absent file[\"out/b.txt\"]\n  ensure output.message == input.name\n";
    let input = tmp("input.json", r#"{"name":"Ada"}"#);
    let contract = tmp("exists.acl", &format!("acl 0.2\n{HEAD}{body}}}\n"));
    for (writes, status, reason) in [
        (json!([{"path":"out/a.txt","content":"Ada"}]), "VERIFIED", Value::Null),
        (json!([]), "FAILED", json!("ensure failed: exists file[\"out/a.txt\"]")),
        (json!([{"path":"out/a.txt","content":"Ada"},{"path":"out/b.txt","content":"x"}]), "FAILED", json!("ensure failed: absent file[\"out/b.txt\"]")),
    ] {
        let proposals = tmp("exists.json", &json!([{"output":{"message":"Ada"},"writes":writes}]).to_string());
        let (_, stdout, stderr) = acl(&["run", contract.to_str().unwrap(), input.to_str().unwrap(), proposals.to_str().unwrap()]);
        let receipt = &serde_json::from_str::<Value>(&stdout).unwrap_or_else(|_| panic!("{stderr}"))["receipt"];
        assert_eq!(receipt["status"], status);
        if !reason.is_null() {
            assert_eq!(receipt["trace"][0]["rollback"], reason);
        }
    }
}

#[test]
fn string_literals_may_contain_spaces_in_v2() {
    let input = tmp("input.json", r#"{"name":"Ada Lovelace"}"#);
    let contract = tmp("space.acl", &format!("acl 0.2\n{HEAD}  require input.name != \"Grace Hopper\"\n  ensure output.message == \"Ada Lovelace\"\n}}\n"));
    let proposals = tmp("space.json", &json!([{"output":{"message":"Ada Lovelace"},"writes":[]}]).to_string());
    let (code, _, stderr) = acl(&["run", contract.to_str().unwrap(), input.to_str().unwrap(), proposals.to_str().unwrap()]);
    assert_eq!(code, 0, "{stderr}");
}

#[test]
fn update_validation_is_semantic_and_version_preserving() {
    let base = "contract U v1.0 {\n  input a Int\n  output n Int\n  allow write \"x.txt\"\n  infer t\n  budget attempts 1\n  budget calls 1\n  ensure output.n == input.a\n}\n";
    let flipped = base.replace("ensure output.n == input.a", "ensure input.a == output.n\n  ensure 5 >= output.n");
    let cases = tmp("cases.json", r#"[{"input":{"a":1},"accept":true,"proposals":[{"output":{"n":1},"writes":[]}]},{"input":{"a":9},"accept":false,"proposals":[{"output":{"n":9},"writes":[]}]}]"#);
    let old = tmp("u1.acl", base);
    let new = tmp("u2.acl", &flipped);
    let (code, stdout, stderr) = acl(&["validate-update", old.to_str().unwrap(), new.to_str().unwrap(), cases.to_str().unwrap()]);
    assert_eq!(code, 0, "{stderr}");
    let evidence: Value = serde_json::from_str(&stdout).unwrap();
    assert_eq!(evidence["added"], json!([["ensure", "5", ">=", "output.n"]]));
    let migrated = tmp("u3.acl", &format!("acl 0.2\n{flipped}"));
    let (code, _, stderr) = acl(&["validate-update", old.to_str().unwrap(), migrated.to_str().unwrap(), cases.to_str().unwrap()]);
    assert_eq!(code, 2);
    assert!(stderr.contains("language version must be preserved"), "{stderr}");
}

#[test]
fn init_can_emit_v2() {
    let spec = concat!(env!("CARGO_MANIFEST_DIR"), "/examples/author/spec.json");
    let (code, stdout, stderr) = acl(&["init", spec, "--lang", "0.2"]);
    assert_eq!(code, 0, "{stderr}");
    assert!(stdout.starts_with("acl 0.2\ncontract "));
    let path = tmp("init.acl", &stdout);
    let (code, out, stderr) = acl(&["check", path.to_str().unwrap()]);
    assert_eq!(code, 0, "{stderr}");
    assert_eq!(serde_json::from_str::<Value>(&out).unwrap()["lang"], "0.2");
}
