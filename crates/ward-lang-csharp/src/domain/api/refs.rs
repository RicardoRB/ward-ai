//! Types, parameters, type parameters and modifiers of a C# API signature, read from the tree. A
//! keyword alias is mapped to its System name, and a type variable is replaced by its position so
//! that a renamed one is the same type.

use crate::domain::syntax::{child, children, text};
use std::collections::{BTreeMap, BTreeSet};
use ward_analysis_api::domain::api::{ApiParameter, ApiTypeParameter, ApiTypeRef, ApiVisibility};
use ward_analysis_api::domain::ir::SyntaxNode;

/// The type variables in scope, by name to position key (`!0`, `!!0`).
pub type Variables = BTreeMap<String, String>;

const ALIASES: [(&str, &str); 16] = [
    ("int", "System.Int32"),
    ("uint", "System.UInt32"),
    ("long", "System.Int64"),
    ("ulong", "System.UInt64"),
    ("short", "System.Int16"),
    ("ushort", "System.UInt16"),
    ("byte", "System.Byte"),
    ("sbyte", "System.SByte"),
    ("bool", "System.Boolean"),
    ("char", "System.Char"),
    ("float", "System.Single"),
    ("double", "System.Double"),
    ("decimal", "System.Decimal"),
    ("string", "System.String"),
    ("object", "System.Object"),
    ("void", "System.Void"),
];

/// The type of a void method or a constructor.
pub fn void() -> ApiTypeRef {
    ApiTypeRef::of("void")
}

/// Reads the types of a signature with the type variables in scope.
#[derive(Debug, Clone)]
pub struct Refs {
    variables: Variables,
}

impl Refs {
    pub fn new(variables: Variables) -> Self {
        Self { variables }
    }

    /// Reads a `type_`, `return_type` or `type_name` node.
    pub fn type_of(&self, node: &SyntaxNode) -> ApiTypeRef {
        let mut tokens = Vec::new();
        leaves(node, &mut tokens);
        let key = self.join(&tokens, true);
        ApiTypeRef { text: self.join(&tokens, false), erasure: erase(&key), key, nullable: false }
    }

    fn join(&self, tokens: &[&str], normalized: bool) -> String {
        let mut out = String::new();
        for token in tokens {
            let piece = if normalized { self.normalize(token) } else { token };
            if out.chars().next_back().is_some_and(word_char) && piece.chars().next().is_some_and(word_char) {
                out.push(' ');
            }
            out.push_str(piece);
        }
        out
    }

    fn normalize<'t>(&'t self, token: &'t str) -> &'t str {
        if let Some(variable) = self.variables.get(token) {
            return variable;
        }
        ALIASES.iter().find(|(alias, _)| *alias == token).map_or(token, |(_, name)| name)
    }

    /// A reader that also knows the given method type parameters, as `!!n`.
    #[must_use]
    pub fn with_method_variables(&self, names: &[String]) -> Self {
        let mut all = self.variables.clone();
        for (at, name) in names.iter().enumerate() {
            all.insert(name.clone(), format!("!!{at}"));
        }
        Self::new(all)
    }

    /// The parameters of a `parameter_list`, if any.
    pub fn parameters(&self, list: Option<&SyntaxNode>) -> Vec<ApiParameter> {
        list.map(|node| children(node, "parameter").map(|p| self.parameter(p)).collect()).unwrap_or_default()
    }

    fn parameter(&self, parameter: &SyntaxNode) -> ApiParameter {
        let plain = self.type_of(child(parameter, "type_").unwrap_or(parameter));
        let passing = children(parameter, "parameter_modifier")
            .map(text)
            .find(|word| matches!(word.as_str(), "ref" | "out" | "in"));
        let type_ref = match passing {
            None => plain,
            Some(word) => ApiTypeRef {
                text: format!("{word} {}", plain.text),
                key: format!("{word} {}", plain.key),
                erasure: format!("{word} {}", plain.erasure),
                nullable: false,
            },
        };
        ApiParameter { type_ref, has_default: child(parameter, "default_argument").is_some() }
    }

    /// The type parameters of a declaration with the constraints of its `where` clauses.
    pub fn type_parameters(&self, names: &[String], clauses: &[&SyntaxNode]) -> Vec<ApiTypeParameter> {
        names
            .iter()
            .map(|name| ApiTypeParameter { name: name.clone(), bounds: self.bounds(name, clauses), variance: String::new() })
            .collect()
    }

    fn bounds(&self, name: &str, clauses: &[&SyntaxNode]) -> Vec<ApiTypeRef> {
        clauses
            .iter()
            .filter(|clause| child(clause, "type_parameter").is_some_and(|p| text(p) == name))
            .flat_map(|clause| children(clause, "type_parameter_constraint").map(|c| self.type_of(c)))
            .collect()
    }
}

/// The names of the type parameters a `type_parameter_list` declares.
pub fn names(list: Option<&SyntaxNode>) -> Vec<String> {
    list.map(|node| {
        children(node, "type_parameter_declaration")
            .map(|declaration| text(child(declaration, "type_parameter").unwrap_or(declaration)))
            .collect()
    })
    .unwrap_or_default()
}

/// Whether the last parameter is `params`.
pub fn is_varargs(list: Option<&SyntaxNode>) -> bool {
    list.and_then(|node| children(node, "parameter").last())
        .is_some_and(|last| children(last, "parameter_modifier").any(|m| text(m) == "params"))
}

fn leaves<'n>(node: &'n SyntaxNode, tokens: &mut Vec<&'n str>) {
    if node.children.is_empty() {
        tokens.push(node.fields.get("text").map_or("", String::as_str));
    }
    for c in &node.children {
        leaves(c, tokens);
    }
}

fn word_char(c: char) -> bool {
    c.is_alphanumeric() || c == '_' || c == '!'
}

/// The key without type arguments.
fn erase(key: &str) -> String {
    let mut out = String::new();
    let mut depth = 0_usize;
    for c in key.chars() {
        match c {
            '<' => depth += 1,
            '>' => depth = depth.saturating_sub(1),
            _ if depth == 0 => out.push(c),
            _ => {}
        }
    }
    out
}

const PUBLIC: &str = "public";
const PROTECTED: &str = "protected";
const INTERNAL: &str = "internal";
const PRIVATE: &str = "private";
const ACCESS: [&str; 4] = [PUBLIC, PROTECTED, INTERNAL, PRIVATE];

/// The modifiers written before a declaration, with the accessibility they give.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Modifiers {
    words: BTreeSet<String>,
}

impl Modifiers {
    /// The `modifier` children of `declaration`.
    pub fn of(declaration: &SyntaxNode) -> Self {
        Self { words: children(declaration, "modifier").map(text).collect() }
    }

    /// The modifiers of a declaration the compiler writes, such as `public`.
    pub fn word(word: &str) -> Self {
        Self { words: BTreeSet::from([word.to_owned()]) }
    }

    /// The modifiers of an accessor: the accessibility it writes replaces the property's.
    #[must_use]
    pub fn with_accessor(&self, accessor: &SyntaxNode) -> Self {
        let written: BTreeSet<String> = children(accessor, "accessor_modifier")
            .map(text)
            .filter(|word| ACCESS.contains(&word.as_str()))
            .collect();
        if written.is_empty() {
            return self.clone();
        }
        let mut words: BTreeSet<String> = self.words.iter().filter(|w| !ACCESS.contains(&w.as_str())).cloned().collect();
        words.extend(written);
        Self { words }
    }

    pub fn has(&self, word: &str) -> bool {
        self.words.contains(word)
    }

    /// Who can see the declaration: `protected internal` counts as protected, because a subclass
    /// in another assembly sees it; `internal` and `private protected` stay in the assembly.
    pub fn visibility(&self, declared: ApiVisibility) -> ApiVisibility {
        if self.has(PUBLIC) {
            ApiVisibility::Public
        } else if self.has(PROTECTED) && self.has(PRIVATE) {
            ApiVisibility::Package
        } else if self.has(PROTECTED) {
            ApiVisibility::Protected
        } else if self.has(INTERNAL) {
            ApiVisibility::Package
        } else if self.has(PRIVATE) {
            ApiVisibility::Private
        } else {
            declared
        }
    }
}
