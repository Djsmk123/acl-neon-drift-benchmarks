//! Accept/reject corpus for the checker. Reject files start with `# expect: <error substring>`;
//! accept files marked `# hole:` document contracts the current checker wrongly accepts.
use std::{fs, path::Path, process::Command};

fn check(path: &Path) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_acl"))
        .args(["check", path.to_str().unwrap()])
        .output()
        .expect("run acl")
}

fn corpus(kind: &str) -> Vec<std::path::PathBuf> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests").join(kind);
    assert!(dir.is_dir(), "missing corpus {kind}");
    let mut files: Vec<_> = fs::read_dir(dir)
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.extension().is_some_and(|x| x == "acl"))
        .collect();
    files.sort();
    files
}

#[test]
fn accepted_contracts_check() {
    let files = corpus("accept");
    assert!(files.len() >= 10);
    for path in files {
        let out = check(&path);
        assert!(out.status.success(), "{}: {}", path.display(), String::from_utf8_lossy(&out.stderr));
    }
}

#[test]
fn rejected_contracts_report_expected_error() {
    let files = corpus("reject");
    assert!(files.len() >= 20);
    for path in files {
        let source = fs::read_to_string(&path).unwrap();
        let expect = source
            .lines()
            .next()
            .and_then(|line| line.strip_prefix("# expect: "))
            .unwrap_or_else(|| panic!("{} lacks an expect header", path.display()));
        let out = check(&path);
        let stderr = String::from_utf8_lossy(&out.stderr);
        assert_eq!(out.status.code(), Some(2), "{}", path.display());
        assert!(stderr.contains(expect), "{}: expected {expect:?}, got {stderr:?}", path.display());
    }
}

#[test]
fn v2_accepted_contracts_check() {
    let files = corpus("v2/accept");
    assert!(files.len() >= 7);
    for path in files {
        let out = check(&path);
        assert!(out.status.success(), "{}: {}", path.display(), String::from_utf8_lossy(&out.stderr));
        let json: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
        assert_eq!(json["lang"], "0.2", "{}", path.display());
    }
}

#[test]
fn v2_rejected_contracts_report_expected_error() {
    let files = corpus("v2/reject");
    assert!(files.len() >= 15);
    for path in files {
        let source = fs::read_to_string(&path).unwrap();
        let expect = source.lines().next().and_then(|line| line.strip_prefix("# expect: ")).unwrap();
        let out = check(&path);
        let stderr = String::from_utf8_lossy(&out.stderr);
        assert_eq!(out.status.code(), Some(2), "{}", path.display());
        assert!(stderr.contains(expect), "{}: expected {expect:?}, got {stderr:?}", path.display());
    }
}

/// Every 0.1 contract the old checker wrongly accepted is rejected once marked `acl 0.2`,
/// except the file invariant, which 0.2 makes satisfiable instead (missing-file semantics).
#[test]
fn v1_holes_are_closed_under_v2() {
    for path in corpus("accept").into_iter().filter(|p| p.file_name().unwrap().to_str().unwrap().starts_with("hole_")) {
        let source = fs::read_to_string(&path).unwrap();
        let marked = format!("acl 0.2\n{source}");
        let tmp = std::env::temp_dir().join(format!("acl-v2-{}", path.file_name().unwrap().to_str().unwrap()));
        fs::write(&tmp, marked).unwrap();
        let out = check(&tmp);
        let name = path.file_name().unwrap().to_str().unwrap();
        let fixed_by_semantics = name == "hole_file_invariant.acl";
        assert_eq!(out.status.success(), fixed_by_semantics, "{name}: {}", String::from_utf8_lossy(&out.stderr));
    }
}
