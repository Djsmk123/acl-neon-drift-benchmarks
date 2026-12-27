use super::{digest, ident, path_ok, read, Result};
use serde_json::{json, Value};
use std::{
    collections::BTreeMap,
    fs,
    io::Write,
    path::Path,
    process::{Command, Stdio},
};

type Snapshot = BTreeMap<String, String>;

pub fn artifact_source(source: &str) -> bool {
    let header = source
        .lines()
        .map(str::trim)
        .find(|line| !line.is_empty() && !line.starts_with('#'))
        .unwrap_or("");
    matches!(
        header.split_whitespace().collect::<Vec<_>>().as_slice(),
        ["gate", ..] | ["contract", _, "0.1"]
    )
}

pub struct Plan<'a> {
    id: &'a str,
    allowed: Vec<&'a str>,
    required: Vec<&'a str>,
    protected: Vec<&'a str>,
    validator: &'a str,
    timeout: u32,
    neon: bool,
    /// Neon dialect: the number of logic cases that must pass, from `require logic tests N`.
    logic_tests: Option<usize>,
}

impl Plan<'_> {
    pub fn json(&self) -> Value {
        json!({"gate":self.id,"allowed":self.allowed,"required":self.required,"protected":self.protected,"validator":self.validator,"timeout_seconds":self.timeout,"logic_tests":self.logic_tests})
    }
}

fn snapshot(root: &Path) -> Result<Snapshot> {
    fn visit(dir: &Path, root: &Path, files: &mut Snapshot) -> Result<()> {
        for entry in fs::read_dir(dir).map_err(|e| e.to_string())? {
            let entry = entry.map_err(|e| e.to_string())?;
            let path = entry.path();
            let kind = entry.file_type().map_err(|e| e.to_string())?;
            let key = path
                .strip_prefix(root)
                .unwrap()
                .to_str()
                .filter(|key| path_ok(key))
                .ok_or("invalid artifact path")?;
            if kind.is_dir() {
                visit(&path, root, files)?
            } else if kind.is_file() {
                files.insert(
                    key.to_owned(),
                    fs::read_to_string(&path).map_err(|e| format!("{key}: {e}"))?,
                );
            } else {
                return Err(format!("unsupported artifact: {key}"));
            }
        }
        Ok(())
    }
    if !root.symlink_metadata().map_err(|e| e.to_string())?.is_dir() {
        return Err("expected directory".into());
    }
    let mut files = Snapshot::new();
    visit(root, root, &mut files)?;
    Ok(files)
}

pub fn compile(source: &str) -> Result<Plan<'_>> {
    let mut lines = source
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with('#'));
    let header: Vec<_> = lines.next().unwrap_or("").split_whitespace().collect();
    let neon = matches!(header.as_slice(), ["contract", id, "0.1"] if ident(id));
    if !neon && !matches!(header.as_slice(), ["gate", id, "v1"] if ident(id)) {
        return Err("expected gate NAME v1".into());
    }
    let mut allowed = Vec::new();
    let mut required = Vec::new();
    let mut validator = None;
    let mut protected = Vec::new();
    let mut timeout = None;
    let mut logic_tests = None;
    let mut reject = false;
    let mut commit = false;
    for line in lines {
        match line.split_whitespace().collect::<Vec<_>>().as_slice() {
            ["allow", "change", path] if path_ok(path) => allowed.push(*path),
            ["protect", path] if neon && path_ok(path) => protected.push(*path),
            ["require", "logic", "tests", count] if neon && validator.is_none() => {
                logic_tests = Some(
                    count
                        .parse::<usize>()
                        .ok()
                        .filter(|n| (1..=1000).contains(n))
                        .ok_or("invalid logic test count")?,
                );
                validator = Some("dart_logic")
            }
            ["timeout", seconds] if neon && timeout.is_none() => {
                timeout = Some(
                    seconds
                        .parse::<u32>()
                        .ok()
                        .filter(|n| (1..=60).contains(n))
                        .ok_or("invalid timeout")?,
                );
            }
            ["on", "violation", "reject"] if neon && !reject => reject = true,
            ["on", "success", "commit"] if neon && !commit => commit = true,
            ["require", "file", path] if !neon && path_ok(path) => required.push(*path),
            ["verify", id] if !neon && ident(id) && validator.is_none() => validator = Some(*id),
            _ => return Err(format!("invalid gate declaration: {line}")),
        }
    }
    if neon {
        if timeout.is_none()
            || !reject
            || !commit
            || allowed.iter().any(|path| protected.contains(path))
        {
            return Err("incomplete or conflicting Neon Drift contract".into());
        }
        required.extend(&allowed);
        required.extend(&protected);
    }
    Ok(Plan {
        id: header[1],
        allowed,
        required,
        protected,
        validator: validator.ok_or("missing validator")?,
        timeout: timeout.unwrap_or(20),
        neon,
        logic_tests,
    })
}

/// Validator output, typed. The receipt keeps the raw JSON; decisions use this.
struct Evidence {
    passed: bool,
    /// Neon dialect: `[status, case id, ...]` per logic case.
    cases: Option<Vec<(String, String)>>,
}

impl Evidence {
    fn parse(raw: &Value, need_cases: bool) -> Result<Self> {
        let passed = raw["passed"].as_bool().ok_or("missing validator verdict")?;
        let cases = match raw.get("cases") {
            Some(Value::Array(items)) => Some(
                items
                    .iter()
                    .map(|case| {
                        (
                            case[0].as_str().unwrap_or_default().to_owned(),
                            case[1].as_str().unwrap_or_default().to_owned(),
                        )
                    })
                    .collect(),
            ),
            _ if need_cases && passed => return Err("missing logic test evidence".into()),
            _ => None,
        };
        Ok(Self { passed, cases })
    }

    /// All of cases 01..=count passed, and there are exactly `count` cases.
    fn all_cases_pass(&self, count: usize) -> bool {
        let cases = self.cases.as_deref().unwrap_or_default();
        let passing: std::collections::BTreeSet<_> =
            cases.iter().filter(|(status, _)| status == "PASS").map(|(_, id)| id.as_str()).collect();
        cases.len() == count && (1..=count).all(|n| passing.contains(format!("{n:02}").as_str()))
    }
}

/// A candidate snapshot that passed every check of the plan. Only `run` can create one, and
/// `publish` accepts nothing else, so an unverified snapshot cannot be published. It owns the
/// exact files that were checked: later changes to the candidate directory are not published.
struct Verified {
    staged: Snapshot,
}

fn publish(verified: &Verified, dest: &str) -> Result<()> {
    let root = Path::new(dest);
    fs::create_dir(root).map_err(|e| format!("create publication: {e}"))?;
    for (key, text) in &verified.staged {
        let path = root.join(key);
        if let Err(err) = fs::create_dir_all(path.parent().unwrap()).and_then(|_| fs::write(path, text)) {
            fs::remove_dir_all(root)
                .map_err(|cleanup| format!("publication failed: {err}; cleanup: {cleanup}"))?;
            return Err(format!("publication failed: {err}"));
        }
    }
    Ok(())
}

pub fn run(
    contract: &str,
    baseline: &str,
    candidate: &str,
    name: &str,
    adapter: &str,
    destination: Option<&str>,
) -> Result<bool> {
    let source = read(contract)?;
    let plan = compile(&source)?;
    if plan.validator != name {
        return Err("validator binding mismatch".into());
    }
    let before = snapshot(Path::new(baseline))?;
    let staged = snapshot(Path::new(candidate))?;
    let mut changed: Vec<_> = before
        .keys()
        .chain(staged.keys())
        .filter(|key| before.get(*key) != staged.get(*key))
        .collect();
    changed.sort();
    changed.dedup();
    let mut errors = Vec::new();
    for key in &changed {
        if !plan.allowed.contains(&key.as_str()) {
            errors.push(format!("unauthorized change: {key}"))
        }
    }
    for key in plan.required {
        if !staged.contains_key(key) {
            errors.push(format!("missing file: {key}"))
        }
    }
    let mut evidence = Value::Null;
    if errors.is_empty() {
        let mut child = Command::new(adapter)
            .env("ACL_TIMEOUT_SECONDS", plan.timeout.to_string())
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .map_err(|e| format!("validator launch: {e}"))?;
        let sent = child
            .stdin
            .take()
            .unwrap()
            .write_all(json!(staged).to_string().as_bytes());
        let output = child.wait_with_output().map_err(|e| e.to_string())?;
        sent.map_err(|e| e.to_string())?;
        if !output.status.success() {
            return Err("validator process failed".into());
        }
        evidence = serde_json::from_slice(&output.stdout)
            .map_err(|e| format!("validator response: {e}"))?;
        let typed = Evidence::parse(&evidence, plan.neon)?;
        if !typed.passed {
            errors.push(format!("{name} failed"))
        } else if let Some(count) = plan.logic_tests {
            if !typed.all_cases_pass(count) {
                errors.push(format!("expected {count} passing logic cases"));
            }
        }
    }
    let accepted = errors.is_empty();
    let candidate_sha256 = digest(&json!(staged));
    // The only way to a `Verified` value is through every check above.
    let verified = accepted.then(|| Verified { staged: staged.clone() });
    if let (Some(dest), Some(verified)) = (destination, &verified) {
        publish(verified, dest)?;
    }
    println!(
        "{}",
        json!({"gate":plan.id,"status":if accepted {"VERIFIED"} else {"REJECTED"},
        "contract_sha256":format!("{:x}",<sha2::Sha256 as sha2::Digest>::digest(source.as_bytes())),
        "baseline_sha256":digest(&json!(before)),"candidate_sha256":candidate_sha256,
        "changes":changed,"validator":name,"evidence":evidence,"violations":errors})
    );
    Ok(accepted)
}
