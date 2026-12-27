//! Interpreter for checked proposal contracts.
use crate::ast::{Lang, Mode, Op, Operand, Phase, Schema, Term, Ty};
use crate::check::{compile, CheckedContract};
use crate::{digest, Result};
use serde_json::{json, Map, Value};
use sha2::{Digest, Sha256};

fn kind(value: &Value) -> Option<Ty> {
    if value.is_string() {
        Some(Ty::Str)
    } else if value.is_i64() {
        Some(Ty::Int)
    } else if value.is_boolean() {
        Some(Ty::Bool)
    } else {
        None
    }
}

fn validate(schema: &Schema, value: &Value) -> Result<()> {
    let object = value.as_object().ok_or("expected object")?;
    if schema.len() != object.len()
        || schema
            .iter()
            .any(|(key, ty)| object.get(key.as_str()).and_then(kind) != Some(*ty))
    {
        return Err("schema mismatch".into());
    }
    Ok(())
}

/// The run-time value of an operand. In acl 0.1 a missing file resolves to `None`, which makes
/// the enclosing check fail. In acl 0.2 a missing file is `null`: unequal to every string, equal
/// to another missing file (see docs/TYPES.md). Inputs and outputs are schema-checked first.
fn value(lang: Lang, operand: &Operand, input: &Value, output: &Value, files: &Map<String, Value>) -> Option<Value> {
    match &operand.term {
        Term::Input(key) => input.get(key.as_str()).cloned(),
        Term::Output(key) => output.get(key.as_str()).cloned(),
        Term::File(path) => match (files.get(path.as_str()), lang) {
            (Some(text), _) => Some(text.clone()),
            (None, Lang::V1) => None,
            (None, Lang::V2) => Some(Value::Null),
        },
        Term::ModifiedFiles => Some(json!(files.len())),
        Term::Lit(_) => serde_json::from_str(&operand.raw).ok(),
    }
}

fn holds(contract: &CheckedContract, check: &crate::ast::Check, input: &Value, output: &Value, files: &Map<String, Value>) -> bool {
    let lang = contract.lang;
    let present = || match &check.left.term {
        Term::File(path) => files.contains_key(path.as_str()),
        _ => false,
    };
    match (check.op, &check.right) {
        (Op::Exists, None) => present(),
        (Op::Absent, None) => !present(),
        (op, Some(right)) => value(lang, &check.left, input, output, files)
            .zip(value(lang, right, input, output, files))
            .is_some_and(|(lhs, rhs)| match op {
                Op::Eq => lhs == rhs,
                Op::Ne => lhs != rhs,
                Op::Le => lhs.as_i64() <= rhs.as_i64(),
                _ => lhs.as_i64() >= rhs.as_i64(),
            }),
        _ => false,
    }
}

fn check(
    contract: &CheckedContract,
    phase: Phase,
    input: &Value,
    output: &Value,
    files: &Map<String, Value>,
) -> Result<()> {
    for check in contract.checks.iter().filter(|check| check.phase == phase) {
        if !holds(contract, check, input, output, files) {
            return Err(match &check.right {
                Some(right) => format!("{} failed: {} {} {}", phase.name(), check.left.raw, check.op.symbol(), right.raw),
                None => format!("{} failed: {} {}", phase.name(), check.op.symbol(), check.left.raw),
            });
        }
    }
    Ok(())
}

fn attempt(
    contract: &CheckedContract,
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
    check(contract, Phase::Invariant, input, output, &files)?;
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
            .filter(|p| crate::path_ok(p))
            .ok_or("invalid path")?;
        let content = action["content"].as_str().ok_or("invalid content")?;
        let mut allowed = false;
        for rule in contract.rules.iter().filter(|rule| rule.pattern.matches(path)) {
            if rule.mode == Mode::Deny {
                return Err(format!("denied write {path}"));
            }
            allowed = true;
        }
        if !allowed {
            return Err(format!("unauthorized write {path}"));
        }
        files.insert(path.into(), json!(content));
        check(contract, Phase::Invariant, input, output, &files)?;
    }
    check(contract, Phase::Ensure, input, output, &files)?;
    Ok(json!({"files":files,"output":output}))
}

/// Run a checked contract over a proposal list and produce its receipt.
pub fn evaluate(contract: &CheckedContract, source: &str, input: &Value, proposals: &Value) -> Result<Value> {
    validate(&contract.input, input)?;
    check(contract, Phase::Require, input, &Value::Null, &Map::new())?;
    let mut trace = Vec::new();
    let mut calls = 0;
    let mut result = Value::Null;
    for proposal in proposals
        .as_array()
        .ok_or("expected proposal array")?
        .iter()
        .take(contract.attempts)
    {
        match attempt(contract, input, proposal, &mut calls) {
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

pub fn execute(source: &str, input: &Value, proposals: &Value) -> Result<Value> {
    evaluate(&compile(source)?, source, input, proposals)
}
