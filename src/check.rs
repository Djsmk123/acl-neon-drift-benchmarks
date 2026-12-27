//! Parse proposal-contract source into raw declarations, then type-check them into a
//! `CheckedContract`. The interpreter only accepts checked contracts.
//!
//! Source whose first declaration is `acl 0.2` is checked under the 0.2 rules: JSON string
//! literals may contain spaces, `file[...]` is a `String?`, `exists` / `absent` are available,
//! errors carry line numbers, and contracts that cannot behave as written are rejected
//! (see docs/TYPES.md). Anything else keeps the original 0.1 behaviour byte for byte.
use crate::ast::{Check, Ident, Lang, Lit, Mode, Op, Operand, Pattern, Phase, RelPath, Rule, Schema, Term, Ty};
use crate::Result;
use serde_json::{json, Value};
use std::collections::BTreeMap;

pub struct CheckedContract {
    pub lang: Lang,
    /// `Name@vMAJOR.MINOR`, as it appears in receipts.
    pub name: String,
    pub input: Schema,
    pub output: Schema,
    pub rules: Vec<Rule>,
    pub checks: Vec<Check>,
    pub attempts: usize,
    pub calls: usize,
    pub stage: Ident,
    /// acl 0.2 only: declarations that are legal but probably mistakes.
    pub warnings: Vec<String>,
}

impl CheckedContract {
    /// The `acl check` description of the contract. 0.1 output is unchanged; 0.2 adds the
    /// language version and warnings.
    pub fn json(&self) -> Value {
        let mut out = json!({"name":self.name,"stage":self.stage.as_str(),"input":schema_json(&self.input),
            "output":schema_json(&self.output),"rules":rules_json(&self.rules),
            "checks":self.checks.iter().map(Check::tuple).collect::<Vec<_>>(),
            "attempts":self.attempts,"calls":self.calls});
        if self.lang == Lang::V2 {
            out["lang"] = json!(self.lang.name());
            out["warnings"] = json!(self.warnings);
        }
        out
    }

    /// Whether a write to `path` passes the permission rules.
    pub fn writable(&self, path: &str) -> bool {
        writable(&self.rules, path)
    }
}

fn writable(rules: &[Rule], path: &str) -> bool {
    let matching = || rules.iter().filter(|rule| rule.pattern.matches(path));
    matching().any(|rule| rule.mode == Mode::Allow) && !matching().any(|rule| rule.mode == Mode::Deny)
}

pub fn schema_json(schema: &Schema) -> Value {
    json!(schema
        .iter()
        .map(|(key, ty)| (key.as_str(), ty.name()))
        .collect::<BTreeMap<_, _>>())
}

fn rules_json(rules: &[Rule]) -> Value {
    json!(rules
        .iter()
        .map(|rule| (rule.mode.name(), rule.pattern.to_string()))
        .collect::<Vec<_>>())
}

struct RawCheck {
    line: usize,
    phase: Phase,
    left: String,
    op: Op,
    right: Option<String>,
}

/// Declarations as written, before operands are resolved against the schemas.
struct RawContract {
    lang: Lang,
    name: String,
    input: Schema,
    output: Schema,
    rules: Vec<Rule>,
    rule_lines: Vec<usize>,
    checks: Vec<RawCheck>,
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

/// acl 0.2 tokens: whitespace separates tokens except inside a double-quoted JSON string,
/// which may appear anywhere in a token (`"a b"`, `file["x.txt"]`).
fn tokenize(line: &str, number: usize) -> Result<Vec<String>> {
    let mut tokens = Vec::new();
    let mut current = String::new();
    let (mut quoted, mut escaped) = (false, false);
    for ch in line.chars() {
        if quoted {
            current.push(ch);
            if escaped {
                escaped = false;
            } else if ch == '\\' {
                escaped = true;
            } else if ch == '"' {
                quoted = false;
            }
        } else if ch.is_whitespace() {
            if !current.is_empty() {
                tokens.push(std::mem::take(&mut current));
            }
        } else {
            quoted = ch == '"';
            current.push(ch);
        }
    }
    if quoted {
        return Err(format!("line {number}: unterminated string"));
    }
    if !current.is_empty() {
        tokens.push(current);
    }
    Ok(tokens)
}

fn parse(source: &str) -> Result<RawContract> {
    let mut contract = RawContract {
        lang: Lang::V1,
        name: String::new(),
        input: Schema::new(),
        output: Schema::new(),
        rules: Vec::new(),
        rule_lines: Vec::new(),
        checks: Vec::new(),
        attempts: 0,
        calls: 0,
        stage: None,
    };
    let mut closed = false;
    let mut first = true;
    for (index, line) in source.lines().enumerate() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let number = index + 1;
        if std::mem::take(&mut first) && line.split_whitespace().collect::<Vec<_>>() == ["acl", "0.2"] {
            contract.lang = Lang::V2;
            continue;
        }
        let owned = match contract.lang {
            Lang::V1 => line.split_whitespace().map(String::from).collect(),
            Lang::V2 => tokenize(line, number)?,
        };
        let tokens: Vec<&str> = owned.iter().map(String::as_str).collect();
        if closed {
            return Err("content after contract".into());
        }
        let v2 = contract.lang == Lang::V2;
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
                contract.rule_lines.push(number);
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
                contract.checks.push(RawCheck {
                    line: number,
                    phase: Phase::parse(phase).unwrap(),
                    left: left.to_string(),
                    op: Op::parse(op).unwrap(),
                    right: Some(right.to_string()),
                })
            }
            [phase, op, operand] if v2 && Phase::parse(phase).is_some() && Op::unary(op).is_some() => {
                contract.checks.push(RawCheck {
                    line: number,
                    phase: Phase::parse(phase).unwrap(),
                    left: operand.to_string(),
                    op: Op::unary(op).unwrap(),
                    right: None,
                })
            }
            _ => return Err(format!("invalid declaration at line {number}")),
        }
    }
    if !closed
        || contract.stage.is_none()
        || contract.attempts == 0
        || contract.calls == 0
        || !contract.checks.iter().any(|check| check.phase == Phase::Ensure)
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
        let ty = if contract.lang == Lang::V2 { Ty::OptStr } else { Ty::Str };
        Some((Term::File(path), ty))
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
    let v2 = raw.lang == Lang::V2;
    let at = |line: usize, message: String| if v2 { format!("line {line}: {message}") } else { message };
    let mut checks = Vec::new();
    for check in &raw.checks {
        let (left, left_ty) = operand(&raw, &check.left, check.phase).map_err(|e| at(check.line, e))?;
        let right = match &check.right {
            None => {
                if !matches!(left.term, Term::File(_)) {
                    return Err(at(check.line, format!("{} needs a file[...] operand, got {}", check.op.symbol(), check.left)));
                }
                None
            }
            Some(text) => {
                let (right, right_ty) = operand(&raw, text, check.phase).map_err(|e| at(check.line, e))?;
                let compatible = if v2 { left_ty.comparable(right_ty) } else { left_ty == right_ty };
                if !compatible || (check.op.ordering() && left_ty != Ty::Int) {
                    return Err(at(check.line, format!("type mismatch: {} {} {text}", check.left, check.op.symbol())));
                }
                Some(right)
            }
        };
        checks.push(Check { phase: check.phase, left, op: check.op, right, line: check.line });
    }
    let mut contract = CheckedContract {
        lang: raw.lang,
        name: raw.name,
        input: raw.input,
        output: raw.output,
        rules: raw.rules,
        checks,
        attempts: raw.attempts,
        calls: raw.calls,
        stage: raw.stage.expect("parse requires a stage"),
        warnings: Vec::new(),
    };
    if v2 {
        contract.warnings = soundness(&contract, &raw.rule_lines)?;
    }
    Ok(contract)
}

/// acl 0.2 checks that a well-typed contract can behave as written. Returns warnings, or the
/// first error.
fn soundness(contract: &CheckedContract, rule_lines: &[usize]) -> Result<Vec<String>> {
    let mut warnings = Vec::new();
    // Permissions: duplicates, contradictions, allows that a deny removes entirely.
    let covers = |outer: &Pattern, inner: &Pattern| match (outer, inner) {
        (Pattern::Exact(a), Pattern::Exact(b)) => a == b,
        (Pattern::Prefix(_), Pattern::Exact(b)) => outer.matches(b.as_str()),
        (Pattern::Prefix(a), Pattern::Prefix(b)) => a == b || outer.matches(b.as_str()),
        (Pattern::Exact(_), Pattern::Prefix(_)) => false,
    };
    let overlap = |a: &Pattern, b: &Pattern| covers(a, b) || covers(b, a);
    for (j, rule) in contract.rules.iter().enumerate() {
        let line = rule_lines[j];
        for earlier in &contract.rules[..j] {
            if earlier.pattern == rule.pattern {
                return Err(if earlier.mode == rule.mode {
                    format!("line {line}: duplicate rule {} write \"{}\"", rule.mode.name(), rule.pattern)
                } else {
                    format!("line {line}: conflicting allow and deny for \"{}\"", rule.pattern)
                });
            }
        }
    }
    for (i, allow) in contract.rules.iter().enumerate().filter(|(_, r)| r.mode == Mode::Allow) {
        if let Some(deny) = contract.rules.iter().find(|r| r.mode == Mode::Deny && covers(&r.pattern, &allow.pattern)) {
            return Err(format!(
                "line {}: allow \"{}\" is removed entirely by deny \"{}\"",
                rule_lines[i], allow.pattern, deny.pattern
            ));
        }
    }
    for (i, deny) in contract.rules.iter().enumerate().filter(|(_, r)| r.mode == Mode::Deny) {
        if !contract.rules.iter().any(|r| r.mode == Mode::Allow && overlap(&r.pattern, &deny.pattern)) {
            warnings.push(format!("line {}: deny \"{}\" matches nothing that is allowed", rule_lines[i], deny.pattern));
        }
    }
    // Assertions: reachable files, no vacuous or self-comparisons.
    for check in &contract.checks {
        let line = check.line;
        for operand in std::iter::once(&check.left).chain(check.right.as_ref()) {
            if let Term::File(path) = &operand.term {
                if !contract.writable(path.as_str()) {
                    return Err(format!("line {line}: {} can never be written", operand.raw));
                }
            }
        }
        if let Some(right) = &check.right {
            if matches!((&check.left.term, &right.term), (Term::Lit(_), Term::Lit(_))) {
                return Err(format!("line {line}: vacuous assertion compares two literals"));
            }
            if check.left.term == right.term {
                return Err(format!("line {line}: assertion compares {} with itself", check.left.raw));
            }
        }
    }
    let constrains = |operand: &Operand| matches!(operand.term, Term::Output(_) | Term::File(_) | Term::ModifiedFiles);
    if !contract.checks.iter().any(|c| c.phase == Phase::Ensure && (constrains(&c.left) || c.right.as_ref().is_some_and(constrains))) {
        return Err("no ensure constrains the proposal (outputs, files or modified_files)".into());
    }
    bounds(contract)?;
    // Unused declarations.
    let mentioned = |term: &dyn Fn(&Term) -> bool| {
        contract.checks.iter().any(|c| term(&c.left.term) || c.right.as_ref().is_some_and(|r| term(&r.term)))
    };
    for key in contract.input.keys() {
        if !mentioned(&|t| matches!(t, Term::Input(k) if k == key)) {
            warnings.push(format!("input {} is never checked", key.as_str()));
        }
    }
    for key in contract.output.keys() {
        if !mentioned(&|t| matches!(t, Term::Output(k) if k == key)) {
            warnings.push(format!("output {} is never checked", key.as_str()));
        }
    }
    Ok(warnings)
}

/// Literal bounds on Int terms. Every check must hold on an accepted proposal, so bounds on the
/// same term combine. `modified_files` lies in 0..=calls, and an invariant on it is also
/// checked with no files written, so it must admit 0.
fn bounds(contract: &CheckedContract) -> Result<()> {
    let mut ranges: BTreeMap<String, (i64, i64, usize)> = BTreeMap::new();
    for check in &contract.checks {
        let Some(right) = &check.right else { continue };
        let (term, op, value) = match (&check.left.term, &right.term) {
            (Term::Lit(Lit::Int(n)), t) if !matches!(t, Term::Lit(_)) => (&right.raw, flip(check.op), *n),
            (t, Term::Lit(Lit::Int(n))) if !matches!(t, Term::Lit(_)) => (&check.left.raw, check.op, *n),
            _ => continue,
        };
        let (lo, hi) = match op {
            Op::Eq => (value, value),
            Op::Le => (i64::MIN, value),
            Op::Ge => (value, i64::MAX),
            _ => continue,
        };
        let is_files = term == "modified_files";
        if is_files && check.phase == Phase::Invariant && lo > 0 {
            return Err(format!(
                "line {}: invariant {} {} {} fails before the first write",
                check.line, check.left.raw, check.op.symbol(), right.raw
            ));
        }
        let start = if is_files { (0, contract.calls as i64, check.line) } else { (i64::MIN, i64::MAX, check.line) };
        let range = ranges.entry(term.clone()).or_insert(start);
        range.0 = range.0.max(lo);
        range.1 = range.1.min(hi);
        range.2 = check.line;
        if range.0 > range.1 {
            let why = if is_files { format!(" (at most {} files can be written)", contract.calls) } else { String::new() };
            return Err(format!("line {}: bounds on {term} cannot all hold{why}", range.2));
        }
    }
    Ok(())
}

fn flip(op: Op) -> Op {
    match op {
        Op::Le => Op::Ge,
        Op::Ge => Op::Le,
        other => other,
    }
}

pub fn compile(source: &str) -> Result<CheckedContract> {
    typecheck(parse(source)?)
}
