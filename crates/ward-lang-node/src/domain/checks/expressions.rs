//! The checks of expressions and class members that read only the syntax tree.

use std::collections::BTreeSet;
use ward_analysis_api::domain::ir::{SourceUnit, SyntaxNode};
use ward_analysis_engine::domain::check::{COMMENT_KIND, RuleCheck, text};
use ward_analysis_engine::domain::rule::RuleMatch;

const EXPRESSION: &str = "singleExpression";
const BINARY_PARTS: usize = 3;

/// The children of `node` that are not comments.
fn code(node: &SyntaxNode) -> Vec<&SyntaxNode> {
    node.children
        .iter()
        .filter(|child| child.kind != COMMENT_KIND)
        .collect()
}

/// Reports a `+` chain that mixes string literals with other operands, which a template literal
/// says more plainly.
#[derive(Debug, Clone)]
pub struct StringConcatCheck {
    message: String,
}

impl StringConcatCheck {
    /// The check.
    #[must_use]
    pub const fn new(message: String) -> Self {
        Self { message }
    }

    fn visit(&self, node: &SyntaxNode, found: &mut Vec<RuleMatch>) {
        if !is_concatenation(node) {
            for child in &node.children {
                self.visit(child, found);
            }
            return;
        }
        let mut operands = Vec::new();
        collect_operands(node, &mut operands);
        let strings = operands
            .iter()
            .filter(|o| is_string_literal(&text(o)))
            .count();
        if strings > 0 && strings < operands.len() {
            found.push(RuleMatch::at(node.span, self.message.clone()));
        }
        for operand in operands {
            self.visit(operand, found);
        }
    }
}

impl RuleCheck for StringConcatCheck {
    fn matches(&self, root: &SyntaxNode, _unit: &SourceUnit) -> Vec<RuleMatch> {
        let mut found = Vec::new();
        self.visit(root, &mut found);
        found
    }
}

fn is_concatenation(node: &SyntaxNode) -> bool {
    let parts = code(node);
    node.kind == EXPRESSION
        && parts.len() == BINARY_PARTS
        && parts[1].kind == "'+'"
        && parts[0].kind == EXPRESSION
        && parts[2].kind == EXPRESSION
}

fn collect_operands<'t>(node: &'t SyntaxNode, out: &mut Vec<&'t SyntaxNode>) {
    if is_concatenation(node) {
        let parts = code(node);
        collect_operands(parts[0], out);
        collect_operands(parts[2], out);
    } else if let Some(inner) = parenthesized(node) {
        collect_operands(inner, out);
    } else {
        out.push(node);
    }
}

/// The one expression inside `( ... )`.
fn parenthesized(node: &SyntaxNode) -> Option<&SyntaxNode> {
    let parts = code(node);
    let wraps = node.kind == EXPRESSION
        && parts.len() == BINARY_PARTS
        && parts[0].kind == "'('"
        && parts[2].kind == "')'"
        && parts[1].kind == "expressionSequence";
    if !wraps {
        return None;
    }
    let inside = code(parts[1]);
    (inside.len() == 1 && inside[0].kind == EXPRESSION).then(|| inside[0])
}

/// Whether `source` is one quoted string, or one template literal without a backtick inside.
fn is_string_literal(source: &str) -> bool {
    let chars: Vec<char> = source.chars().collect();
    let (Some(&quote), Some(&last)) = (chars.first(), chars.last()) else {
        return false;
    };
    if chars.len() < 2 || quote != last || !matches!(quote, '\'' | '"' | '`') {
        return false;
    }
    let inner = &chars[1..chars.len() - 1];
    if quote == '`' {
        return !inner.contains(&'`');
    }
    let mut index = 0;
    while index < inner.len() {
        match inner[index] {
            '\\' if index + 1 < inner.len() => index += 2,
            '\\' => return false,
            c if c == quote => return false,
            _ => index += 1,
        }
    }
    true
}

/// Reports a class member that repeats the name of an earlier member after another name came
/// between them, so the overloads of one name are not together.
#[derive(Debug, Clone)]
pub struct OverloadGroupingCheck {
    message: String,
}

const MEMBER_MODIFIERS: [&str; 10] = [
    "public",
    "private",
    "protected",
    "static",
    "readonly",
    "abstract",
    "override",
    "async",
    "declare",
    "accessor",
];

fn is_name(token: &str) -> bool {
    let mut chars = token.chars();
    chars
        .next()
        .is_some_and(|c| c.is_ascii_alphabetic() || c == '_' || c == '$')
        && chars.all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '$')
}

fn leaf_texts(node: &SyntaxNode, out: &mut Vec<String>) {
    if node.children.is_empty() {
        out.push(node.fields.get("text").cloned().unwrap_or_default());
        return;
    }
    for child in &node.children {
        leaf_texts(child, out);
    }
}

/// The name a member declares: its first name token that is no modifier, `#name` for a private
/// one, empty when it declares none.
fn member_name(member: &SyntaxNode) -> String {
    let mut tokens = Vec::new();
    leaf_texts(member, &mut tokens);
    for (index, token) in tokens.iter().enumerate() {
        let next = tokens.get(index + 1);
        if token == "#"
            && let Some(next) = next
        {
            return format!("#{next}");
        }
        let accessor = matches!(token.as_str(), "get" | "set") && next.is_some_and(|n| is_name(n));
        if !accessor && !MEMBER_MODIFIERS.contains(&token.as_str()) && is_name(token) {
            return token.clone();
        }
    }
    String::new()
}

impl OverloadGroupingCheck {
    /// The check.
    #[must_use]
    pub const fn new(message: String) -> Self {
        Self { message }
    }

    fn collect(&self, node: &SyntaxNode, matches: &mut Vec<RuleMatch>) {
        if node.kind == "classTail" {
            self.misplaced(node, matches);
        }
        for child in &node.children {
            self.collect(child, matches);
        }
    }

    fn misplaced(&self, body: &SyntaxNode, matches: &mut Vec<RuleMatch>) {
        let mut declared = BTreeSet::new();
        let mut previous = String::new();
        for member in code(body).into_iter().filter(|m| m.kind == "classElement") {
            let name = member_name(member);
            if name.is_empty() {
                previous.clear();
                continue;
            }
            if declared.contains(&name) && name != previous {
                matches.push(RuleMatch::at(member.span, self.message.clone()));
            }
            declared.insert(name.clone());
            previous = name;
        }
    }
}

impl RuleCheck for OverloadGroupingCheck {
    fn matches(&self, root: &SyntaxNode, _unit: &SourceUnit) -> Vec<RuleMatch> {
        let mut matches = Vec::new();
        self.collect(root, &mut matches);
        matches
    }
}

#[cfg(test)]
mod tests {
    use super::is_string_literal;

    #[test]
    fn a_string_literal_is_one_quoted_string() {
        assert!(is_string_literal("'a\\'b'"));
        assert!(is_string_literal("\"x\""));
        assert!(is_string_literal("`a ${b}`"));
        assert!(!is_string_literal("'a' + 'b'"));
        assert!(!is_string_literal("x"));
        assert!(!is_string_literal("'"));
    }
}
