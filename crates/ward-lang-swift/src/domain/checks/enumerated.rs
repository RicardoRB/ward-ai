//! `swift-unused-enumerated`: a loop over `.enumerated()` that keeps only half of the pair, where
//! the chain in between does not need the other half.
use super::trees::{child, compact, descendants, leaves, token};
use ward_analysis_api::domain::ir::{SourceUnit, SyntaxNode};
use ward_analysis_engine::domain::check::RuleCheck;
use ward_analysis_engine::domain::rule::RuleMatch;

/// The calls of a chain that hand the pair to a function passed by name.
const PAIR_READERS: [&str; 7] = ["filter", "sorted", "map", "compactMap", "flatMap", "min", "max"];
/// The calls whose closure takes two elements.
const COMPARING: [&str; 3] = ["sorted", "min", "max"];

/// The check of the rule.
pub struct UnusedEnumerated {
    /// The rule's message.
    pub message: String,
}

impl RuleCheck for UnusedEnumerated {
    fn matches(&self, root: &SyntaxNode, _unit: &SourceUnit) -> Vec<RuleMatch> {
        descendants(root, "for_in_statement")
            .into_iter()
            .filter(|statement| is_unused(statement))
            .map(|statement| RuleMatch::at(statement.span, self.message.clone()))
            .collect()
    }
}

fn is_unused(statement: &SyntaxNode) -> bool {
    let Some(at) = statement.children.iter().position(|part| token(part) == Some("in")) else { return false };
    let Some(sequence) = statement.children.get(at + 1) else { return false };
    let pattern = statement.children[..at].iter().find_map(|part| {
        std::iter::once(part).filter(|p| p.kind == "tuple_pattern").chain(descendants(part, "tuple_pattern")).next()
    });
    let Some(offset_dropped) = pattern.and_then(dropped_half) else { return false };
    let calls = descendants(sequence, "postfix_expression");
    calls.iter().any(|call| is_enumerated(call)) && !calls.iter().any(|call| needs_pair(call, offset_dropped))
}

/// Whether the pattern is `(_, name)` or `(name, _)`: true when the offset is the dropped half.
fn dropped_half(pattern: &SyntaxNode) -> Option<bool> {
    let [first, _, second] = child(pattern, "tuple_pattern_element_list")?.children.as_slice() else { return None };
    let (first, second) = (compact(first), compact(second));
    let is_name = |text: &str| text != "_" && text.chars().all(|c| c.is_alphanumeric() || c == '_' || c == '`');
    match (first.as_str(), second.as_str()) {
        ("_", name) if is_name(name) => Some(true),
        (name, "_") if is_name(name) => Some(false),
        _ => None,
    }
}

/// The name of the member that `call` calls.
fn called(call: &SyntaxNode) -> Option<&str> {
    let callee = call.children.first()?;
    let parts = leaves(callee);
    let [.., dot, name] = parts.as_slice() else { return None };
    (token(dot) == Some(".")).then(|| token(name)).flatten()
}

fn is_enumerated(call: &SyntaxNode) -> bool {
    called(call) == Some("enumerated") && call.children.get(1).is_some_and(|arguments| compact(arguments) == "()")
}

/// Whether `call`, a call after `.enumerated()`, needs the half the loop drops.
fn needs_pair(call: &SyntaxNode, offset_dropped: bool) -> bool {
    let Some((callee, arguments)) = call.children.split_first() else { return false };
    if !descendants(callee, "postfix_expression").into_iter().chain([callee]).any(is_enumerated) {
        return false;
    }
    let method = called(call).unwrap_or_default();
    let mut closures = Vec::new();
    let mut paths = Vec::new();
    for part in arguments {
        outermost(part, "closure_expression", &mut closures);
        outermost(part, "key_path_expression", &mut paths);
    }
    if closures.is_empty() && paths.is_empty() {
        // a function passed by name may read either half
        return PAIR_READERS.contains(&method) && !arguments.iter().all(|part| compact(part) == "()");
    }
    if !offset_dropped {
        return true;
    }
    let pairs = if COMPARING.contains(&method) { 2 } else { 1 };
    !closures.iter().all(|closure| reads_only_elements(closure, pairs))
        || !paths.iter().all(|path| compact(path).starts_with("\\.element") || compact(path).starts_with("\\.1"))
}

/// The nodes of `kind` that are arguments of the call itself, not of a call inside an argument.
fn outermost<'a>(node: &'a SyntaxNode, kind: &str, found: &mut Vec<&'a SyntaxNode>) {
    if node.kind == kind {
        found.push(node);
        return;
    }
    if node.kind == "postfix_expression" && node.children.len() > 1 {
        return;
    }
    node.children.iter().for_each(|part| outermost(part, kind, found));
}

/// Whether every use the closure makes of its `pairs` pairs is `.element`.
fn reads_only_elements(closure: &SyntaxNode, pairs: usize) -> bool {
    let signature = child(closure, "closure_signature");
    let names = signature.map(parameter_names);
    if names.as_ref().is_some_and(|names| names.len() != pairs) {
        return false;
    }
    let mut tokens = Vec::new();
    for part in &closure.children {
        if signature.is_none_or(|signature| !std::ptr::eq(signature, part)) {
            body_tokens(part, names.is_none(), &mut tokens);
        }
    }
    tokens.iter().enumerate().all(|(at, text)| {
        // a text with an interpolation may hold a use
        let interpolated = text.contains("\\(");
        let used = match &names {
            Some(names) => names.iter().any(|name| name == text),
            None => text.strip_prefix('$').is_some_and(|index| index.parse::<usize>().is_ok()),
        };
        // `$1` of a closure that takes one pair is the second half of it
        let split = names.is_none() && used && text[1..].parse::<usize>().is_ok_and(|index| index >= pairs);
        let next: String = tokens.iter().skip(at + 1).take(2).copied().collect();
        !interpolated && !split && (!used || next.starts_with(".element") || next.starts_with(".1"))
    })
}

/// The tokens of a closure's body; the short names of a closure inside it are its own.
fn body_tokens<'a>(node: &'a SyntaxNode, short_names: bool, out: &mut Vec<&'a str>) {
    if short_names && node.kind == "closure_expression" {
        return;
    }
    if node.children.is_empty() {
        out.extend(token(node).filter(|_| node.kind != "comment"));
        return;
    }
    node.children.iter().for_each(|part| body_tokens(part, short_names, out));
}

/// The names of the parameters a closure writes, with or without parentheses and types.
fn parameter_names(signature: &SyntaxNode) -> Vec<String> {
    let tokens: Vec<&str> = leaves(signature).into_iter().filter_map(token).collect();
    // a capture list comes first
    let written = match tokens.first() {
        Some(&"[") => tokens.iter().position(|t| *t == "]").map_or(&[][..], |end| &tokens[end + 1..]),
        _ => &tokens[..],
    };
    let base = usize::from(written.first() == Some(&"("));
    let mut names = Vec::new();
    let mut depth = 0_usize;
    let mut starts = base == 0;
    for text in written {
        match *text {
            "in" | "->" | "throws" | "async" => break,
            "(" | "[" | "<" => {
                depth += 1;
                starts = depth == base;
            }
            ")" | "]" | ">" => depth = depth.saturating_sub(1),
            "," => starts = depth == base,
            name => {
                if starts {
                    names.push(name.to_owned());
                }
                starts = false;
            }
        }
    }
    names
}
