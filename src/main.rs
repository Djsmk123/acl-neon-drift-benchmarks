use serde_json::{json, Map, Value};
mod gate;
mod author;
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeMap,
    env, fs,
    io::{self, Read},
};

type Result<T> = std::result::Result<T, String>;
type Schema = BTreeMap<String, String>;

#[derive(Default)]
struct Contract {
    name: String,
    input: Schema,
    output: Schema,
    rules: Vec<(String, String)>,
    checks: Vec<(String, String, String, String)>,
    attempts: usize,
    calls: usize,
    stage: String,
}

fn ident(name: &str) -> bool {
    name.starts_with(|ch: char| ch.is_ascii_alphabetic())
        && name
            .bytes()
            .all(|ch| ch.is_ascii_alphanumeric() || ch == b'_')
}
fn path_ok(path: &str) -> bool {
    path.split('/').all(|part| {
        !part.is_empty()
            && part != "."
            && part != ".."
            && part
                .bytes()
                .all(|ch| ch.is_ascii_alphanumeric() || b"._-".contains(&ch))
    })
}
fn literal_path(token: &str) -> Result<String> {
    serde_json::from_str::<String>(token).map_err(|_| "expected quoted path".into())
}
fn file_key(token: &str) -> Option<String> {
    let key = literal_path(token.strip_prefix("file[")?.strip_suffix(']')?).ok()?;
    path_ok(&key).then_some(key)
}
fn kind(value: &Value) -> Option<&'static str> {
    if value.is_string() {
        Some("String")
    } else if value.is_i64() {
        Some("Int")
    } else if value.is_boolean() {
        Some("Bool")
    } else {
        None
    }
}
impl Contract {
    fn operand_type(&self, term: &str, phase: &str) -> Result<String> {
        let result = if let Some(key) = term.strip_prefix("input.") {
            self.input.get(key).cloned()
        } else if let Some(key) = term.strip_prefix("output.") {
            self.output.get(key).filter(|_| phase == "ensure").cloned()
        } else if term == "modified_files" && phase != "require" {
            Some("Int".into())
        } else if file_key(term).is_some() && phase != "require" {
            Some("String".into())
        } else {
            serde_json::from_str::<Value>(term)
                .ok()
                .as_ref()
                .and_then(kind)
                .map(String::from)
        };
        result.ok_or_else(|| format!("invalid {phase} operand {term}"))
    }
}
fn compile(source: &str) -> Result<Contract> {
    let mut contract = Contract::default();
    let mut closed = false;
    for (index, line) in source.lines().enumerate() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let tokens: Vec<_> = line.split_whitespace().collect();
        if closed {
            return Err("content after contract".into());
        }
        match tokens.as_slice() {
            ["contract", name, version, "{"]
                if contract.name.is_empty()
                    && ident(name)
                    && version
                        .strip_prefix('v')
                        .and_then(|v| v.split_once('.'))
                        .is_some_and(|(a, b)| {
                            [a, b]
                                .iter()
                                .all(|s| !s.is_empty() && s.bytes().all(|c| c.is_ascii_digit()))
                        }) =>
            {
                contract.name = format!("{name}@{version}")
            }
            _ if contract.name.is_empty() => return Err("expected contract header".into()),
            ["}"] => closed = true,
            [section @ ("input" | "output"), key, ty @ ("String" | "Bool" | "Int")]
                if ident(key) =>
            {
                let schema = if *section == "input" {
                    &mut contract.input
                } else {
                    &mut contract.output
                };
                if schema.insert(key.to_string(), ty.to_string()).is_some() {
                    return Err(format!("duplicate {key}"));
                }
            }
            [mode @ ("allow" | "deny"), "write", pattern] => {
                let pattern = literal_path(pattern)?;
                if !path_ok(pattern.strip_suffix("/**").unwrap_or(&pattern)) {
                    return Err("invalid path pattern".into());
                }
                contract.rules.push((mode.to_string(), pattern));
            }
            ["budget", key @ ("calls" | "attempts"), limit] => {
                let slot = if *key == "calls" {
                    &mut contract.calls
                } else {
                    &mut contract.attempts
                };
                if *slot != 0 {
                    return Err("duplicate budget".into());
                }
                *slot = limit
                    .parse()
                    .ok()
                    .filter(|n| (1..=10000).contains(n))
                    .ok_or("invalid budget")?;
            }
            ["infer", stage] if ident(stage) && contract.stage.is_empty() => {
                contract.stage = stage.to_string()
            }
            [phase @ ("require" | "ensure" | "invariant"), left, op @ ("==" | "!=" | "<=" | ">="), right] => {
                contract.checks.push((
                    phase.to_string(),
                    left.to_string(),
                    op.to_string(),
                    right.to_string(),
                ))
            }
            _ => return Err(format!("invalid declaration at line {}", index + 1)),
        }
    }
    if !closed
        || contract.stage.is_empty()
        || contract.attempts == 0
        || contract.calls == 0
        || !contract.checks.iter().any(|check| check.0 == "ensure")
    {
        return Err("incomplete contract".into());
    }
    for (phase, left, op, right) in &contract.checks {
        let ty = contract.operand_type(left, phase)?;
        if ty != contract.operand_type(right, phase)?
            || (["<=", ">="].contains(&op.as_str()) && ty != "Int")
        {
            return Err(format!("type mismatch: {left} {op} {right}"));
        }
    }
    Ok(contract)
}
fn validate(schema: &Schema, value: &Value) -> Result<()> {
    let object = value.as_object().ok_or("expected object")?;
    if schema.len() != object.len()
        || schema
            .iter()
            .any(|(key, ty)| object.get(key).and_then(kind) != Some(ty.as_str()))
    {
        return Err("schema mismatch".into());
    }
    Ok(())
}
fn check(
    contract: &Contract,
    phase: &str,
    input: &Value,
    output: &Value,
    files: &Map<String, Value>,
) -> Result<()> {
    let resolve = |term: &str| -> Option<Value> {
        if let Some(key) = term.strip_prefix("input.") {
            input.get(key).cloned()
        } else if let Some(key) = term.strip_prefix("output.") {
            output.get(key).cloned()
        } else if let Some(key) = file_key(term) {
            files.get(&key).cloned()
        } else if term == "modified_files" {
            Some(json!(files.len()))
        } else {
            serde_json::from_str(term).ok()
        }
    };
    for (when, left, op, right) in &contract.checks {
        if when != phase {
            continue;
        }
        let passed =
            resolve(left)
                .zip(resolve(right))
                .is_some_and(|(lhs, rhs)| match op.as_str() {
                    "==" => lhs == rhs,
                    "!=" => lhs != rhs,
                    "<=" => lhs.as_i64() <= rhs.as_i64(),
                    _ => lhs.as_i64() >= rhs.as_i64(),
                });
        if !passed {
            return Err(format!("{phase} failed: {left} {op} {right}"));
        }
    }
    Ok(())
}
fn attempt(
    contract: &Contract,
    input: &Value,
    proposal: &Value,
    calls: &mut usize,
) -> Result<Value> {
    let mut files = Map::new();
    let output = &proposal["output"];
    if proposal.as_object().map(Map::len) != Some(2) {
        return Err("invalid proposal".into());
    }
    validate(&contract.output, output)?;
    check(contract, "invariant", input, output, &files)?;
    for action in proposal["writes"]
        .as_array()
        .ok_or("expected writes array")?
    {
        if *calls >= contract.calls {
            return Err("call budget exhausted".into());
        }
        *calls += 1;
        if action.as_object().map(Map::len) != Some(2) {
            return Err("invalid write".into());
        }
        let path = action["path"]
            .as_str()
            .filter(|p| path_ok(p))
            .ok_or("invalid path")?;
        let content = action["content"].as_str().ok_or("invalid content")?;
        let mut allowed = false;
        for (mode, pattern) in &contract.rules {
            if pattern == path
                || pattern
                    .strip_suffix("**")
                    .is_some_and(|prefix| path.starts_with(prefix))
            {
                if mode == "deny" {
                    return Err(format!("denied write {path}"));
                }
                allowed = true;
            }
        }
        if !allowed {
            return Err(format!("unauthorized write {path}"));
        }
        files.insert(path.into(), json!(content));
        check(contract, "invariant", input, output, &files)?;
    }
    check(contract, "ensure", input, output, &files)?;
    Ok(json!({"files":files,"output":output}))
}
fn execute(source: &str, input: &Value, proposals: &Value) -> Result<Value> {
    let contract = compile(source)?;
    validate(&contract.input, input)?;
    check(&contract, "require", input, &Value::Null, &Map::new())?;
    let mut trace = Vec::new();
    let mut calls = 0;
    let mut result = Value::Null;
    for proposal in proposals
        .as_array()
        .ok_or("expected proposal array")?
        .iter()
        .take(contract.attempts)
    {
        match attempt(&contract, input, proposal, &mut calls) {
            Ok(accepted) => {
                result = accepted;
                trace.push(json!("verified"));
                break;
            }
            Err(reason) => trace.push(json!({"rollback":reason})),
        }
    }
    Ok(
        json!({"contract":contract.name,"status":if result.is_null() {"FAILED"} else {"VERIFIED"},
        "trace":trace,"calls":calls,"result":result,"source_sha256":format!("{:x}",Sha256::digest(source.as_bytes())),
        "input_sha256":digest(input),"proposals_sha256":digest(proposals),"result_sha256":digest(&result)}),
    )
}
fn digest(value: &Value) -> String {
    format!("{:x}", Sha256::digest(value.to_string().as_bytes()))
}
fn read(path: &str) -> Result<String> {
    fs::read_to_string(path).map_err(|err| format!("{path}: {err}"))
}
fn parse(data: &str) -> Result<Value> {
    serde_json::from_str(data).map_err(|err| err.to_string())
}
fn cli(args: &[String]) -> Result<bool> {
    match args {
        [cmd, spec] if cmd == "init" => {
            print!("{}", author::generate(&parse(&read(spec)?)?)?);
        }
        [cmd, approved, change, cases] if cmd == "update" || cmd == "validate-update" => {
            let old = read(approved)?;
            let proposed = if cmd == "update" { author::extend(&old, &read(change)?)? } else { read(change)? };
            let evidence = author::verify(&old, &proposed, &parse(&read(cases)?)?)?;
            if cmd == "update" { print!("{proposed}"); } else { println!("{evidence}"); }
        }
        [cmd, contract, baseline, candidate, validator, adapter] if cmd == "gate" => {
            return gate::run(contract, baseline, candidate, validator, adapter,None)
        }
        [cmd, contract, baseline, candidate, validator, adapter, flag, dest] if cmd == "gate" && flag == "--commit" => {
            return gate::run(contract, baseline, candidate, validator, adapter,Some(dest))
        }
        [cmd,path] if cmd == "check" || cmd == "build" => {
            let source = read(path)?;
            if gate::artifact_source(&source) {
                println!("{}",gate::compile(&source)?.json());
                return Ok(true)
            }
            let contract = compile(&source)?;
            println!("{}",json!({"name":contract.name,"stage":contract.stage,"input":contract.input,"output":contract.output,
                "rules":contract.rules,"checks":contract.checks,"attempts":contract.attempts,"calls":contract.calls}));
        }
        [cmd,path,params,agent] if cmd == "run" => {
            let source = read(path)?;
            let input = parse(&read(params)?)?;
            let mut data = String::new();
            if agent == "-" {io::stdin().read_to_string(&mut data).map_err(|err| err.to_string())?;} else {data = read(agent)?;}
            let proposals = parse(&data)?;
            let receipt = execute(&source,&input,&proposals)?;
            println!("{}",json!({"version":1,"source":source,"input":input,"proposals":proposals,"receipt":receipt}));
            return Ok(receipt["status"] == "VERIFIED")
        }
        [cmd,path] if cmd == "verify" || cmd == "replay" => {
            let record = parse(&read(path)?)?;
            if record["version"] != 1 {return Err("unknown record version".into())}
            let receipt = execute(record["source"].as_str().ok_or("missing source")?,&record["input"],&record["proposals"])?;
            if receipt != record["receipt"] {return Err("receipt mismatch".into())}
            println!("{receipt}");
            return Ok(receipt["status"] == "VERIFIED")
        }
        _ => return Err("usage: acl check|build CONTRACT | run CONTRACT INPUT PROPOSALS|- | verify|replay RECORD".into()),
    }
    Ok(true)
}
fn main() {
    match cli(&env::args().skip(1).collect::<Vec<_>>()) {
        Ok(true) => (),
        Ok(false) => std::process::exit(1),
        Err(err) => {
            eprintln!("{err}");
            std::process::exit(2)
        }
    }
}
