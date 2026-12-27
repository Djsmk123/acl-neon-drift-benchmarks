//! Typed syntax for proposal contracts. Identifiers and paths can only be built by validation,
//! so every `Ident` and `RelPath` in a checked contract is known to be well formed.
use std::{collections::BTreeMap, fmt};

pub fn ident(name: &str) -> bool {
    name.starts_with(|ch: char| ch.is_ascii_alphabetic())
        && name
            .bytes()
            .all(|ch| ch.is_ascii_alphanumeric() || ch == b'_')
}

pub fn path_ok(path: &str) -> bool {
    path.split('/').all(|part| {
        !part.is_empty()
            && part != "."
            && part != ".."
            && part
                .bytes()
                .all(|ch| ch.is_ascii_alphanumeric() || b"._-".contains(&ch))
    })
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Ident(String);

impl std::borrow::Borrow<str> for Ident {
    fn borrow(&self) -> &str {
        &self.0
    }
}

impl Ident {
    pub fn new(name: &str) -> Option<Self> {
        ident(name).then(|| Self(name.to_owned()))
    }
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// A relative path with no empty, `.` or `..` segments and only `[A-Za-z0-9._-]` characters.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct RelPath(String);

impl RelPath {
    pub fn new(path: &str) -> Option<Self> {
        path_ok(path).then(|| Self(path.to_owned()))
    }
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// Language version. Source without an `acl 0.2` marker line is `V1` and keeps its original
/// semantics, so existing records replay unchanged.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lang {
    V1,
    V2,
}

impl Lang {
    pub fn name(self) -> &'static str {
        match self {
            Self::V1 => "0.1",
            Self::V2 => "0.2",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ty {
    Str,
    Int,
    Bool,
    /// `file[...]` in acl 0.2: a string, or missing when the file was not written.
    OptStr,
}

impl Ty {
    pub fn parse(name: &str) -> Option<Self> {
        match name {
            "String" => Some(Self::Str),
            "Int" => Some(Self::Int),
            "Bool" => Some(Self::Bool),
            _ => None,
        }
    }
    pub fn name(self) -> &'static str {
        match self {
            Self::Str => "String",
            Self::Int => "Int",
            Self::Bool => "Bool",
            Self::OptStr => "String?",
        }
    }
    /// Types that `==` and `!=` may compare. In acl 0.2 a `String?` compares with a `String`.
    pub fn comparable(self, other: Ty) -> bool {
        self == other || matches!((self, other), (Ty::OptStr, Ty::Str) | (Ty::Str, Ty::OptStr))
    }
}

pub type Schema = BTreeMap<Ident, Ty>;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    Allow,
    Deny,
}

impl Mode {
    pub fn name(self) -> &'static str {
        match self {
            Self::Allow => "allow",
            Self::Deny => "deny",
        }
    }
}

/// `"lib/a.txt"` is `Exact`; `"lib/**"` is `Prefix("lib")` and matches anything under `lib/`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Pattern {
    Exact(RelPath),
    Prefix(RelPath),
}

impl Pattern {
    pub fn matches(&self, path: &str) -> bool {
        match self {
            Self::Exact(exact) => exact.as_str() == path,
            Self::Prefix(base) => path
                .strip_prefix(base.as_str())
                .is_some_and(|rest| rest.starts_with('/')),
        }
    }
}

impl fmt::Display for Pattern {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Exact(path) => f.write_str(path.as_str()),
            Self::Prefix(base) => write!(f, "{}/**", base.as_str()),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Rule {
    pub mode: Mode,
    pub pattern: Pattern,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    Require,
    Invariant,
    Ensure,
}

impl Phase {
    pub fn parse(word: &str) -> Option<Self> {
        match word {
            "require" => Some(Self::Require),
            "invariant" => Some(Self::Invariant),
            "ensure" => Some(Self::Ensure),
            _ => None,
        }
    }
    pub fn name(self) -> &'static str {
        match self {
            Self::Require => "require",
            Self::Invariant => "invariant",
            Self::Ensure => "ensure",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Op {
    Eq,
    Ne,
    Le,
    Ge,
    /// acl 0.2, unary: the file was written.
    Exists,
    /// acl 0.2, unary: the file was not written.
    Absent,
}

impl Op {
    pub fn parse(word: &str) -> Option<Self> {
        match word {
            "==" => Some(Self::Eq),
            "!=" => Some(Self::Ne),
            "<=" => Some(Self::Le),
            ">=" => Some(Self::Ge),
            _ => None,
        }
    }
    pub fn symbol(self) -> &'static str {
        match self {
            Self::Eq => "==",
            Self::Ne => "!=",
            Self::Le => "<=",
            Self::Ge => ">=",
            Self::Exists => "exists",
            Self::Absent => "absent",
        }
    }
    pub fn unary(word: &str) -> Option<Self> {
        match word {
            "exists" => Some(Self::Exists),
            "absent" => Some(Self::Absent),
            _ => None,
        }
    }
    pub fn ordering(self) -> bool {
        matches!(self, Self::Le | Self::Ge)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Lit {
    Str(String),
    Int(i64),
    Bool(bool),
}

impl Lit {
    pub fn ty(&self) -> Ty {
        match self {
            Self::Str(_) => Ty::Str,
            Self::Int(_) => Ty::Int,
            Self::Bool(_) => Ty::Bool,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Term {
    Input(Ident),
    Output(Ident),
    File(RelPath),
    ModifiedFiles,
    Lit(Lit),
}

/// A resolved term together with its source token. Records, receipts and the `check` output
/// render operands from `raw`, so they stay byte-identical to the source.
#[derive(Clone, Debug)]
pub struct Operand {
    pub term: Term,
    pub raw: String,
}

#[derive(Clone, Debug)]
pub struct Check {
    pub phase: Phase,
    pub left: Operand,
    pub op: Op,
    /// `None` for the unary `exists` / `absent` checks.
    pub right: Option<Operand>,
    /// Source line, for diagnostics.
    pub line: usize,
}

impl Check {
    /// The rendered `(phase, left, op, right)` form used in JSON output and revision comparison.
    /// Unary checks render as `(phase, "exists" | "absent", operand, "")`, in source order.
    pub fn tuple(&self) -> (String, String, String, String) {
        let phase = self.phase.name().to_owned();
        match &self.right {
            Some(right) => (phase, self.left.raw.clone(), self.op.symbol().to_owned(), right.raw.clone()),
            None => (phase, self.op.symbol().to_owned(), self.left.raw.clone(), String::new()),
        }
    }

    /// A form that identifies equivalent assertions: `a >= b` becomes `b <= a`, and the
    /// operands of `==` / `!=` are put in a fixed order. Used to compare revisions.
    pub fn canonical(&self) -> (String, String, String, String) {
        let (phase, left, op, right) = self.tuple();
        match self.op {
            Op::Ge => (phase, right, "<=".into(), left),
            Op::Eq | Op::Ne if right < left => (phase, right, op, left),
            _ => (phase, left, op, right),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn identifiers_and_paths_are_validated() {
        assert!(Ident::new("core_total").is_some());
        assert!(Ident::new("1st").is_none() && Ident::new("a-b").is_none() && Ident::new("").is_none());
        assert!(RelPath::new("src/App.jsx").is_some());
        for bad in ["", "/abs", "a//b", "a/./b", "a/../b", "a b", "a/**", "a/"] {
            assert!(RelPath::new(bad).is_none(), "{bad:?}");
        }
    }

    #[test]
    fn patterns_match_exact_paths_and_strict_prefixes() {
        let prefix = Pattern::Prefix(RelPath::new("lib").unwrap());
        assert!(prefix.matches("lib/a.txt") && prefix.matches("lib/x/y.txt"));
        assert!(!prefix.matches("lib") && !prefix.matches("library/a.txt"));
        let exact = Pattern::Exact(RelPath::new("lib/a.txt").unwrap());
        assert!(exact.matches("lib/a.txt") && !exact.matches("lib/a.txt.bak"));
        assert_eq!(prefix.to_string(), "lib/**");
        assert_eq!(exact.to_string(), "lib/a.txt");
    }
}
