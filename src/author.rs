use super::{ast::{Check, Lang}, compile, digest, execute, ident, json, path_ok, Result, Value};
use sha2::{Digest, Sha256};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parse;

    #[test]
    fn revision_keeps_the_good_write_and_rejects_the_missing_one() {
        let source =
            generate(&parse(include_str!("../examples/author/spec.json")).unwrap(), Lang::V1).unwrap();
        let next = extend(&source, include_str!("../examples/author/rules.txt")).unwrap();
        let cases = parse(include_str!("../examples/author/cases.json")).unwrap();
        assert!(verify(&source, &next, &cases).is_ok());
        assert!(verify(
            &source,
            &next.replace("budget calls 1", "budget calls 2"),
            &cases
        )
        .is_err());
        assert!(verify(&source, &next, &json!([cases[0]])).is_err());
        assert!(verify(&source, &source, &cases).is_err());
    }
}

pub fn generate(spec: &Value, lang: Lang) -> Result<String> {
    let obj = spec.as_object().ok_or("expected specification object")?;
    if obj
        .keys()
        .any(|key| !["name", "input", "output", "writes", "ensure"].contains(&key.as_str()))
    {
        return Err("unknown specification field".into());
    }
    let name = spec["name"]
        .as_str()
        .filter(|name| ident(name))
        .ok_or("invalid contract name")?;
    let mut source = if lang == Lang::V2 { "acl 0.2\n".to_owned() } else { String::new() };
    source.push_str(&format!("contract {name} v1.0 {{\n"));
    for section in ["input", "output"] {
        for (key, ty) in spec[section].as_object().ok_or("expected field schema")? {
            let ty = ty
                .as_str()
                .filter(|value| matches!(*value, "String" | "Int" | "Bool"))
                .ok_or("invalid type")?;
            if !ident(key) {
                return Err("invalid field name".into());
            }
            source.push_str(&format!("  {section} {key} {ty}\n"));
        }
    }
    let paths = spec["writes"]
        .as_array()
        .ok_or("expected explicit write paths")?;
    for path in paths {
        if !path.as_str().is_some_and(path_ok) {
            return Err("expected exact relative write path".into());
        }
        source.push_str(&format!("  allow write {path}\n"));
    }
    source.push_str(&format!(
        "  infer propose\n  budget attempts 1\n  budget calls {}\n",
        paths.len().max(1)
    ));
    for assertion in spec["ensure"].as_array().ok_or("expected postconditions")? {
        let expr = assertion
            .as_str()
            .filter(|expr| expr.lines().count() == 1 && !expr.contains(['\n', '\r']))
            .ok_or("expected single-line assertion")?;
        source.push_str(&format!("  ensure {expr}\n"));
    }
    source.push_str("}\n");
    compile(&source)?;
    Ok(source)
}

pub fn extend(old: &str, rules: &str) -> Result<String> {
    compile(old)?;
    let mut lines: Vec<_> = old.lines().map(String::from).collect();
    let end = lines
        .iter()
        .rposition(|line| line.trim() == "}")
        .ok_or("missing closing brace")?;
    let mut additions = Vec::new();
    for line in rules.lines().map(str::trim).filter(|line| !line.is_empty()) {
        if !matches!(line.split_whitespace().next(), Some("ensure" | "invariant")) {
            return Err("updates accept only ensure or invariant declarations".into());
        }
        additions.push(format!("  {line}"));
    }
    lines.splice(end..end, additions);
    Ok(lines.join("\n") + "\n")
}

pub fn verify(old: &str, proposed: &str, suite: &Value) -> Result<Value> {
    let base = compile(old)?;
    let next = compile(proposed)?;
    // Assertions are compared in canonical form, so `a == b` and `b == a` are the same rule.
    let base_checks: Vec<_> = base.checks.iter().map(Check::canonical).collect();
    let next_checks: Vec<_> = next.checks.iter().map(Check::canonical).collect();
    if base.lang != next.lang {
        return Err("language version must be preserved; migrating to acl 0.2 needs a separately reviewed revision".into());
    }
    if base.name != next.name
        || base.input != next.input
        || base.output != next.output
        || base.rules != next.rules
        || base.stage != next.stage
        || base.calls != next.calls
        || base.attempts != next.attempts
        || !base_checks.iter().all(|check| next_checks.contains(check))
    {
        return Err(
            "approved interface, capabilities, budgets, stage and assertions must be preserved"
                .into(),
        );
    }
    let added: Vec<_> = next
        .checks
        .iter()
        .filter(|check| !base_checks.contains(&check.canonical()))
        .map(Check::tuple)
        .collect();
    if added.is_empty() || added.iter().any(|check| check.0 == "require") {
        return Err("expected new postcondition or invariant".into());
    }
    let mut results = Vec::new();
    let mut positive = false;
    let mut regression = false;
    for case in suite.as_array().ok_or("expected fixture array")? {
        let expected = case["accept"].as_bool().ok_or("expected accept boolean")?;
        let run = |source| execute(source, &case["input"], &case["proposals"]);
        let before = run(old)?;
        let after = run(proposed)?;
        let accepted = after["status"] == "VERIFIED";
        if accepted != expected {
            return Err(format!(
                "unexpected verdict for fixture {}",
                results.len() + 1
            ));
        }
        positive |=
            accepted && before["status"] == "VERIFIED" && after["result"] == before["result"];
        regression |= !accepted && before["status"] == "VERIFIED";
        results.push(
            json!({"before":before["status"],"after":after["status"],"expected_accept":expected}),
        );
    }
    if !positive || !regression {
        return Err(
            "need an unchanged accepted result and a formerly accepted regression now rejected"
                .into(),
        );
    }
    Ok(
        json!({"approved_sha256":format!("{:x}",Sha256::digest(old.as_bytes())),
        "proposal_sha256":format!("{:x}",Sha256::digest(proposed.as_bytes())),"fixtures_sha256":digest(suite),
        "added":added,"fixtures":results}),
    )
}
