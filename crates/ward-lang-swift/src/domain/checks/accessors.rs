//! Checks of property declarations, as `SwiftUnusedSetterValueCheck` and
//! `SwiftValidIbinspectableCheck` find them.
use super::trees::{child, compact, descendants, has_token, leaves, token};
use std::collections::HashSet;
use ward_analysis_api::domain::ir::{Span, SyntaxNode};

/// `swift-unused-setter-value`: a `set` accessor whose body never reads its value, unless it is an
/// empty setter of an override.
#[must_use]
pub fn unused_setter_value(root: &SyntaxNode) -> Vec<Span> {
    let mut reported = HashSet::new();
    let mut found = Vec::new();
    for declaration in descendants(root, "variable_declaration") {
        let tokens = leaves(declaration);
        let text = |index: usize| tokens.get(index).and_then(|leaf| token(leaf)).unwrap_or("");
        for i in 1..tokens.len().saturating_sub(1) {
            let accessor = text(i) == "set" && matches!(text(i - 1), "{" | "}") && matches!(text(i + 1), "{" | "(");
            if accessor && is_unused(&text, tokens.len(), i) && reported.insert(tokens[i].span.start_offset()) {
                found.push(tokens[i].span);
            }
        }
    }
    found
}

/// Offsets from `set` of the `)` and the `{` in `set(name) {`.
const SETTER_CLOSE: usize = 3;
const SETTER_BRACE: usize = 4;

fn is_unused<'a>(text: &impl Fn(usize) -> &'a str, len: usize, set: usize) -> bool {
    let open = if text(set + 1) == "{" {
        set + 1
    } else if text(set + SETTER_CLOSE) == ")" && text(set + SETTER_BRACE) == "{" {
        set + SETTER_BRACE
    } else {
        return false;
    };
    let Some(close) = matching_close(text, len, open) else {
        return false;
    };
    let name = if text(set + 1) == "(" { text(set + 2) } else { "newValue" };
    if close == open + 1 && is_override(text, set) {
        return false;
    }
    // A setter that only traps (`set { fatalError("Unavailable") }`) has no value to use.
    let traps = matches!(text(open + 1), "fatalError" | "preconditionFailure") && text(open + 2) == "(";
    !traps && (open + 1..close).all(|k| text(k) != name)
}

fn matching_close<'a>(text: &impl Fn(usize) -> &'a str, len: usize, open: usize) -> Option<usize> {
    let mut depth = 0_i32;
    for k in open..len {
        match text(k) {
            "{" => depth += 1,
            "}" => {
                depth -= 1;
                if depth == 0 {
                    return Some(k);
                }
            }
            _ => {}
        }
    }
    None
}

/// Whether the property whose accessor is at `set` is declared with `override`: walks back out of
/// the accessor block to the `var` of the property and reads the modifiers before it.
fn is_override<'a>(text: &impl Fn(usize) -> &'a str, set: usize) -> bool {
    let mut depth = 0_i32;
    let mut in_modifiers = false;
    for k in (0..set).rev() {
        match text(k) {
            "}" if !in_modifiers => depth += 1,
            "{" if !in_modifiers => depth -= 1,
            "var" if depth < 0 && !in_modifiers => in_modifiers = true,
            "override" if in_modifiers => return true,
            "{" | "}" | ";" | "var" | "let" | "func" if in_modifiers => return false,
            _ => {}
        }
    }
    false
}

const BINDINGS: [&str; 7] = [
    "pattern_initializer_list",
    "variable_name",
    "type_annotation",
    "code_block",
    "getter_setter_block",
    "initializer",
    "pattern",
];
const VALUE_TYPES: [&str; 17] = [
    "Bool", "Int", "Int8", "Int16", "Int32", "Int64", "UInt", "UInt8", "UInt16", "UInt32", "UInt64", "Float", "Double",
    "CGFloat", "CGPoint", "CGSize", "CGRect",
];
const REFERENCE_TYPES: [&str; 8] = ["String", "NSString", "UIColor", "NSColor", "UIImage", "NSImage", "UIFont", "NSFont"];

/// `swift-valid-ibinspectable`: an `@IBInspectable` instance property that is a `let`, has no
/// declared type, or has a type Interface Builder cannot edit.
#[must_use]
pub fn valid_ibinspectable(root: &SyntaxNode) -> Vec<Span> {
    let mut found = Vec::new();
    for kind in ["variable_declaration", "constant_declaration"] {
        for declaration in descendants(root, kind) {
            let header: Vec<&SyntaxNode> = declaration.children.iter().filter(|c| !BINDINGS.contains(&c.kind.as_str())).collect();
            let inspectable = header.iter().any(|node| compact(node).contains("IBInspectable"));
            let instance = !header.iter().any(|node| has_token(node, "static") || has_token(node, "class"));
            let keyword = header.iter().flat_map(|node| leaves(node)).find(|leaf| matches!(token(leaf), Some("let" | "var")));
            let is_let = keyword.is_some_and(|leaf| token(leaf) == Some("let"));
            if inspectable && instance && (is_let || !declared_type(declaration).is_some_and(supported)) {
                found.extend(keyword.map(|leaf| leaf.span));
            }
        }
    }
    found
}

fn declared_type(declaration: &SyntaxNode) -> Option<&SyntaxNode> {
    descendants(declaration, "type_annotation").first().and_then(|annotation| child(annotation, "type_"))
}

/// `text` without the module written before a type, when that module is the type's own.
fn unqualified(text: &str) -> &str {
    match text.split_once('.') {
        Some(("Swift", name)) if !name.starts_with("CG") => name,
        Some(("CoreGraphics" | "Foundation", name)) if name.starts_with("CG") => name,
        Some(("Foundation", "NSString")) => "NSString",
        Some(("UIKit", name)) if name.starts_with("UI") => name,
        Some(("AppKit", name)) if name.starts_with("NS") => name,
        _ => text,
    }
}

fn supported(type_: &SyntaxNode) -> bool {
    let written = compact(type_);
    let text = unqualified(&written);
    let base = text.strip_suffix(['?', '!']);
    match base {
        Some(base) => REFERENCE_TYPES.contains(&base),
        None => VALUE_TYPES.contains(&text) || REFERENCE_TYPES.contains(&text),
    }
}
