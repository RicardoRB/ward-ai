//! Fields initialized to their default.
use crate::domain::radix::{HEX_RADIX, OCTAL_RADIX};
use crate::domain::checks::jnodes::kid;
use crate::domain::checks::members;
use crate::domain::checks::finder_checks::{FindBoxed, Hit};
use std::collections::BTreeSet;
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::{first_descendant, text, visits};

fn is_zero(value: &str) -> bool {
    let cleaned = value.replace('_', "");
    let hex = cleaned.len() > 1 && cleaned[..2].eq_ignore_ascii_case("0x");
    let digits = if hex {
        cleaned.trim_end_matches(['l', 'L'])
    } else {
        cleaned.trim_end_matches(['l', 'L', 'f', 'F', 'd', 'D'])
    };
    let radix = |prefix: &str, base: u32| i64::from_str_radix(&digits[prefix.len()..], base).ok();
    let parsed = if hex {
        radix("0x", HEX_RADIX).map(|n| n as f64)
    } else if digits.len() > 1 && digits[..2].eq_ignore_ascii_case("0b") {
        radix("0b", 2).map(|n| n as f64)
    } else if digits.len() > 1 && digits.starts_with('0') && !digits.contains('.') {
        radix("0", OCTAL_RADIX).map(|n| n as f64)
    } else {
        digits.parse::<f64>().ok()
    };
    parsed == Some(0.0)
}

fn declarators(node: &SyntaxNode) -> Vec<&SyntaxNode> {
    let mut found = Vec::new();
    for child in &node.children {
        if child.kind == "variableDeclarator" {
            found.push(child);
        } else if !matches!(child.kind.as_str(), "classBody" | "block") {
            found.extend(declarators(child));
        }
    }
    found
}

fn default_value(declared: &str, value: &str, only_objects: bool) -> bool {
    if value == "null" {
        return true;
    }
    if only_objects {
        return false;
    }
    match declared {
        "boolean" => value == "false",
        "byte" | "short" | "int" | "long" | "float" | "double" => is_zero(value),
        "char" => matches!(value, "'\\0'" | "'\\u0000'"),
        _ => false,
    }
}

/// A non-final field initialized to the default value of its type.
pub fn explicit_initialization(only_objects: bool) -> FindBoxed {
    Box::new(move |root, _| {
        let mut hits = Vec::new();
        for visit in visits(root, &|k| k == "fieldDeclaration") {
            let wrapper = visit
                .ancestors
                .iter()
                .rev()
                .find(|a| a.kind == "typeDeclaration" || a.kind == members::MEMBER);
            if wrapper.is_some_and(|w| w.children.iter().any(|c| text(c) == "final")) {
                continue;
            }
            let declared = first_descendant(visit.node, "typeType", &BTreeSet::new())
                .map(text)
                .unwrap_or_default();
            for declarator in declarators(visit.node) {
                let value = kid(declarator, "variableInitializer").map(text);
                if value.is_some_and(|v| default_value(&declared, &v, only_objects)) {
                    hits.push(Hit::at(declarator.span));
                }
            }
        }
        hits
    })
}
