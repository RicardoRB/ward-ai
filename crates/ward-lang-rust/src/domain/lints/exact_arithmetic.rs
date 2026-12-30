//! Arithmetic on values that the file declares as floats, `Wrapping`, `Saturating` or strings, which does not
//! overflow. Each name means its binding in the scope of the operation.
use super::declared_paths::is_standard;
use crate::domain::trees::{all, child, text};
use std::collections::BTreeMap;
use ward_analysis_api::domain::ir::{Span, SyntaxNode};

/// The methods of a float that give a float.
const FLOAT_METHODS: [&str; 10] =
    ["abs", "sqrt", "powi", "powf", "min", "max", "floor", "ceil", "round", "clamp"];

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Float,
    /// Wraps or saturates, but still panics on a division by zero.
    Modular,
    Text,
    Other,
}

type Names = BTreeMap<String, Kind>;

struct Scan {
    wrapping: bool,
    saturating: bool,
    found: Vec<Span>,
}

/// The operations of the file with an operand of such a type.
pub fn exact_arithmetic(root: &SyntaxNode) -> Vec<Span> {
    let mut scan = Scan {
        wrapping: is_standard(root, "Wrapping"),
        saturating: is_standard(root, "Saturating"),
        found: Vec::new(),
    };
    scan.visit(root, &mut Names::new());
    scan.found
}

impl Scan {
    /// Walks `node` with the names in sight, which its `let`s and patterns add to.
    fn visit(&mut self, node: &SyntaxNode, names: &mut Names) {
        match node.kind.as_str() {
            "function_" => self.children(node, &mut Names::new()),
            "blockExpression" | "closureExpression" | "matchArm" | "ifExpression" | "iteratorLoopExpression"
            | "predicateLoopExpression" => self.children(node, &mut names.clone()),
            "matchArms" => self.arms(node, names),
            "letStatement" => self.binding(node, names),
            "functionParam" => {
                if let Some(typed) = child(node, "functionParamPattern") {
                    self.bind(typed, child(typed, "type_").map(|t| self.of_type(&text(t))), names);
                }
            }
            "closureParam" => self.bind(node, child(node, "type_").map(|t| self.of_type(&text(t))), names),
            "pattern" => self.bind(node, None, names),
            _ => {
                if node.kind == "expression" && self.is_exact(node, names) {
                    self.found.push(node.span);
                }
                self.children(node, names);
            }
        }
    }

    fn children(&mut self, node: &SyntaxNode, names: &mut Names) {
        node.children.iter().for_each(|c| self.visit(c, names));
    }

    /// Each arm sees what is around the `match` and its own pattern.
    fn arms(&mut self, node: &SyntaxNode, names: &Names) {
        let mut arm = names.clone();
        for one in &node.children {
            if one.kind == "matchArm" {
                arm = names.clone();
                self.children(one, &mut arm);
            } else {
                self.visit(one, &mut arm);
            }
        }
    }

    fn binding(&mut self, node: &SyntaxNode, names: &mut Names) {
        let value = child(node, "expression");
        if let Some(value) = value {
            self.visit(value, names);
        }
        let kind = match child(node, "type_") {
            Some(written) => Some(self.of_type(&text(written))),
            None => value.map(|v| self.kind_of(v, names)),
        };
        if let Some(pattern) = child(node, "patternNoTopAlt") {
            let elements = value.map_or_else(Vec::new, tuple_elements);
            let bound = all(pattern, "identifierPattern");
            if elements.len() > 1 && elements.len() == bound.len() && child(node, "type_").is_none() {
                let kinds: Vec<Kind> = elements.iter().map(|element| self.kind_of(element, names)).collect();
                bound.iter().zip(kinds).for_each(|(one, kind)| self.bind(one, Some(kind), names));
            } else {
                self.bind(pattern, kind, names);
            }
        }
    }

    /// Gives every name of `pattern` the kind, or `Other`, which shadows what was there.
    fn bind(&self, pattern: &SyntaxNode, kind: Option<Kind>, names: &mut Names) {
        for one in all(pattern, "identifierPattern") {
            if let Some(name) = child(one, "identifier").map(text) {
                names.insert(name, kind.unwrap_or(Kind::Other));
            }
        }
    }

    fn of_type(&self, written: &str) -> Kind {
        let value = written.trim_start_matches('&').trim_start_matches("mut");
        let name = value.rsplit_once("::").map_or(value, |(_, last)| last);
        let standard = value == name || value.starts_with("std::") || value.starts_with("core::");
        if matches!(value, "f32" | "f64") {
            Kind::Float
        } else if matches!(value, "String" | "str") {
            Kind::Text
        } else if standard
            && (self.wrapping && name.starts_with("Wrapping<") || self.saturating && name.starts_with("Saturating<"))
        {
            Kind::Modular
        } else {
            Kind::Other
        }
    }

    fn is_exact(&self, node: &SyntaxNode, names: &Names) -> bool {
        let operator = node.children.iter().find_map(|c| match c.kind.as_str() {
            "'+'" | "'-'" | "'*'" | "'/'" | "'%'" | "compoundAssignOperator" => Some(text(c)),
            _ => None,
        });
        let Some(operator) = operator else { return false };
        let kinds: Vec<Kind> =
            node.children.iter().filter(|c| c.kind == "expression").map(|c| self.kind_of(c, names)).collect();
        let divides = operator.starts_with(['/', '%']);
        kinds.contains(&Kind::Float)
            || !divides && kinds.contains(&Kind::Modular)
            || operator.starts_with('+') && kinds.contains(&Kind::Text)
    }

    fn kind_of(&self, value: &SyntaxNode, names: &Names) -> Kind {
        match value.children.as_slice() {
            [only] if only.kind == "literalExpression" => literal_kind(only),
            [only] if only.kind == "pathExpression" => names.get(&text(only)).copied().unwrap_or(Kind::Other),
            [only] if only.kind == "macroInvocation" && text(only).starts_with("format!") => Kind::Text,
            [open, inner, _] if open.kind == "'('" => self.kind_of(inner, names),
            [sign, inner] if matches!(sign.kind.as_str(), "'-'" | "'*'" | "'&'") => self.kind_of(inner, names),
            [_, word, to] if word.kind == "'as'" => self.of_type(&text(to)),
            [left, between, right] if left.kind == "expression" && right.kind == "expression" && between.kind != "','" => {
                let both = [self.kind_of(left, names), self.kind_of(right, names)];
                [Kind::Float, Kind::Modular, Kind::Text].into_iter().find(|k| both.contains(k)).unwrap_or(Kind::Other)
            }
            _ => self.of_call(value, names),
        }
    }

    /// A method of a float or one that makes a string.
    fn of_call(&self, value: &SyntaxNode, names: &Names) -> Kind {
        let method = child(value, "pathExprSegment").map(text);
        let receiver = value.children.first();
        match (method, receiver) {
            (Some(method), _) if method == "to_string" => Kind::Text,
            (Some(method), Some(receiver)) if FLOAT_METHODS.contains(&method.as_str()) => {
                let kind = self.kind_of(receiver, names);
                if kind == Kind::Float { kind } else { Kind::Other }
            }
            (None, Some(callee)) if matches!(text(callee).as_str(), "String::new" | "String::from") => Kind::Text,
            (None, Some(callee)) if self.wrapping && text(callee) == "Wrapping" => Kind::Modular,
            _ => Kind::Other,
        }
    }
}

/// The values of a tuple written in parentheses.
fn tuple_elements(value: &SyntaxNode) -> Vec<&SyntaxNode> {
    match value.children.as_slice() {
        [open, inner, _] if open.kind == "'('" && inner.kind != "expression" => {
            inner.children.iter().filter(|c| c.kind == "expression").collect()
        }
        _ => Vec::new(),
    }
}

fn literal_kind(literal: &SyntaxNode) -> Kind {
    match literal.children.first().map(|c| c.kind.as_str()) {
        Some("FLOAT_LITERAL") => Kind::Float,
        Some("STRING_LITERAL") => Kind::Text,
        _ => Kind::Other,
    }
}
