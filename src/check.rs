//! Parse proposal-contract source into raw declarations, then type-check them into a
//! `CheckedContract`. The interpreter only accepts checked contracts.
use crate::ast::{Check, Ident, Lit, Mode, Op, Operand, Pattern, Phase, RelPath, Rule, Schema, Term, Ty};
use crate::Result;
use serde_json::{json, Value};

pub struct CheckedContract {
    /// `Name@vMAJOR.MINOR`, as it appears in receipts.
    pub name: String,
    pub input: Schema,
    pub output: Schema,
    pub rules: Vec<Rule>,
    pub checks: Vec<Check>,
    pub attempts: usize,
    pub calls: usize,
    pub stage: Ident,
}

impl CheckedContract {
    /// The `acl check` description of the contract.
    pub fn json(&self) -> Value {
        json!({"name":self.name,"stage":self.stage.as_str(),"input":schema_json(&self.input),
            "output":schema_json(&self.output),"rules":rules_json(&self.rules),
            "checks":self.checks.iter().map(Check::tuple).collect::<Vec<_>>(),
            "attempts":self.attempts,"calls":self.calls})
    }
}

pub fn schema_json(schema: &Schema) -> Value {
    json!(schema
        .iter()
        .map(|(key, ty)| (key.as_str(), ty.name()))
        .collect::<std::collections::BTreeMap<_, _>>())
}

fn rules_json(rules: &[Rule]) -> Value {
    json!(rules
        .iter()
        .map(|rule| (rule.mode.name(), rule.pattern.to_string()))
        .collect::<Vec<_>>())
}

/// Declarations as written, before operands are resolved against the schemas.
#[derive(Default)]
struct RawContract {
    name: String,
    input: Schema,
    output: Schema,
    rules: Vec<Rule>,
    checks: Vec<(Phase, String, Op, String)>,
    attempts: usize,
    calls: usize,
    stage: Option<Ident>,
}

fn literal_path(token: &str) -> Result<String> {
    serde_json::from_str::<String>(token).map_err(|_| "expected quoted path".into())
}

pub fn file_key(token: &str) -> Option<RelPath> {
    let key = literal_path(token.strip_prefix("file[")?.strip_suffix(']')?).ok()?;
    RelPath::new(&key)
}

fn version_ok(version: &str) -> bool {
    version
        .strip_prefix('v')
        .and_then(|v| v.split_once('.'))
        .is_some_and(|(a, b)| {
            [a, b]
                .iter()
                .all(|s| !s.is_empty() && s.bytes().all(|c| c.is_ascii_digit()))
        })
}

fn parse(source: &str) -> Result<RawContract> {
    let mut contract = RawContract::default();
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
                if contract.name.is_empty() && Ident::new(name).is_some() && version_ok(version) =>
            {
                contract.name = format!("{name}@{version}")
            }
            _ if contract.name.is_empty() => return Err("expected contract header".into()),
            ["}"] => closed = true,
            [section @ ("input" | "output"), key, ty @ ("String" | "Bool" | "Int")] if Ident::new(key).is_some() => {
                let schema = if *section == "input" {
                    &mut contract.input
                } else {
                    &mut contract.output
                };
                let (key, ty) = (Ident::new(key).unwrap(), Ty::parse(ty).unwrap());
                if schema.insert(key.clone(), ty).is_some() {
                    return Err(format!("duplicate {}", key.as_str()));
                }
            }
            [mode @ ("allow" | "deny"), "write", pattern] => {
                let pattern = literal_path(pattern)?;
                let pattern = match pattern.strip_suffix("/**") {
                    Some(base) => RelPath::new(base).map(Pattern::Prefix),
                    None => RelPath::new(&pattern).map(Pattern::Exact),
                }
                .ok_or("invalid path pattern")?;
                let mode = if *mode == "allow" { Mode::Allow } else { Mode::Deny };
                contract.rules.push(Rule { mode, pattern });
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
            ["infer", stage] if Ident::new(stage).is_some() && contract.stage.is_none() => {
                contract.stage = Ident::new(stage)
            }
            [phase, left, op, right] if Phase::parse(phase).is_some() && Op::parse(op).is_some() => {
                contract.checks.push((
                    Phase::parse(phase).unwrap(),
                    left.to_string(),
                    Op::parse(op).unwrap(),
                    right.to_string(),
                ))
            }
            _ => return Err(format!("invalid declaration at line {}", index + 1)),
        }
    }
    if !closed
        || contract.stage.is_none()
        || contract.attempts == 0
        || contract.calls == 0
        || !contract.checks.iter().any(|check| check.0 == Phase::Ensure)
    {
        return Err("incomplete contract".into());
    }
    Ok(contract)
}

/// Resolve one operand in a phase. Phase scoping: `require` sees inputs and literals; `invariant`
/// adds `file[...]` and `modified_files`; `ensure` also sees outputs.
fn resolve(contract: &RawContract, raw: &str, phase: Phase) -> Option<(Term, Ty)> {
    if let Some(key) = raw.strip_prefix("input.") {
        let (key, ty) = contract.input.get_key_value(key)?;
        Some((Term::Input(key.clone()), *ty))
    } else if let Some(key) = raw.strip_prefix("output.") {
        let (key, ty) = contract.output.get_key_value(key).filter(|_| phase == Phase::Ensure)?;
        Some((Term::Output(key.clone()), *ty))
    } else if raw == "modified_files" && phase != Phase::Require {
        Some((Term::ModifiedFiles, Ty::Int))
    } else if let Some(path) = file_key(raw).filter(|_| phase != Phase::Require) {
        Some((Term::File(path), Ty::Str))
    } else {
        let lit = match serde_json::from_str::<Value>(raw).ok()? {
            Value::String(text) => Lit::Str(text),
            Value::Bool(flag) => Lit::Bool(flag),
            value => Lit::Int(value.as_i64()?),
        };
        let ty = lit.ty();
        Some((Term::Lit(lit), ty))
    }
}

fn operand(contract: &RawContract, raw: &str, phase: Phase) -> Result<(Operand, Ty)> {
    let (term, ty) = resolve(contract, raw, phase)
        .ok_or_else(|| format!("invalid {} operand {raw}", phase.name()))?;
    Ok((Operand { term, raw: raw.to_owned() }, ty))
}

fn typecheck(raw: RawContract) -> Result<CheckedContract> {
    let mut checks = Vec::new();
    for (phase, left, op, right) in &raw.checks {
        let (left_operand, left_ty) = operand(&raw, left, *phase)?;
        let (right_operand, right_ty) = operand(&raw, right, *phase)?;
        if left_ty != right_ty || (op.ordering() && left_ty != Ty::Int) {
            return Err(format!("type mismatch: {left} {} {right}", op.symbol()));
        }
        checks.push(Check { phase: *phase, left: left_operand, op: *op, right: right_operand });
    }
    Ok(CheckedContract {
        name: raw.name,
        input: raw.input,
        output: raw.output,
        rules: raw.rules,
        checks,
        attempts: raw.attempts,
        calls: raw.calls,
        stage: raw.stage.expect("parse requires a stage"),
    })
}

pub fn compile(source: &str) -> Result<CheckedContract> {
    typecheck(parse(source)?)
}
