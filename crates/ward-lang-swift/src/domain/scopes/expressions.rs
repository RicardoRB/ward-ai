//! Reads and writes of expressions, string interpolations and `#if` branches, as
//! `SwiftScopeExpressions`, `SwiftInterpolation` and `SwiftScopeConditional` record them.
use super::{IDENTIFIER, Walk, child, text};
use std::collections::HashSet;
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_api::domain::scope::{ReferenceAccess, ScopeKind};

const COMPOUND: [&str; 13] = ["+=", "-=", "*=", "/=", "%=", "&=", "|=", "^=", "<<=", ">>=", "&&=", "||=", "??="];
const DECLARING: [&str; 2] = ["constant_declaration", "variable_declaration"];
const PASSING: [&str; 8] = [
    "statements",
    "statements_impl",
    "statement",
    "declaration",
    "pattern_initializer_list",
    "pattern_initializer",
    "pattern",
    "identifier_pattern",
];

/// The assignment operator of the first operation, `=` for a plain assignment.
pub(crate) fn assignment(operators: &SyntaxNode) -> String {
    match child(operators, "binary_expression").and_then(|first| first.children.first()) {
        Some(operator) if operator.kind == "assignment_operator" => "=".to_owned(),
        Some(operator) => text(operator),
        None => String::new(),
    }
}

/// Whether the first operation assigns, plainly or compounded.
pub(crate) fn assigns_to(operators: &SyntaxNode) -> bool {
    let operator = assignment(operators);
    operator == "=" || COMPOUND.contains(&operator.as_str())
}

/// The identifier a chain of single-child expressions wraps, if it is just a name.
pub(crate) fn plain_name(node: &SyntaxNode) -> Option<&SyntaxNode> {
    let mut current = node;
    while matches!(current.kind.as_str(), "prefix_expression" | "postfix_expression" | "primary_expression")
        && let [only] = current.children.as_slice()
    {
        current = only;
    }
    (current.kind == IDENTIFIER).then_some(current)
}

/// The count of `#` that delimit a raw string literal; its interpolations are `\#…#(...)`.
fn raw_hashes(chars: &[char]) -> usize {
    chars.iter().take_while(|c| **c == '#').count()
}

/// The names read inside each `\(...)` of a string literal: identifiers not after `.`, a word
/// character or `$`, and not followed by a `:` label.
pub(super) fn interpolated_names(literal: &str) -> Vec<String> {
    let chars: Vec<char> = literal.chars().collect();
    let mut names = Vec::new();
    let hashes = raw_hashes(&chars);
    let mut from = find_open(&chars, 0, hashes);
    while let Some(open) = from {
        let start = open + hashes + 2;
        let end = closing(&chars, start);
        names.extend(identifiers(&chars[start..end]));
        from = find_open(&chars, end, hashes);
    }
    names
}

/// Every word inside each `\(...)` of a string literal, members after a `.` and labels included: a
/// call or property named there is used, as the summary of a file records its uses.
pub(crate) fn interpolated_words(literal: &str) -> Vec<String> {
    let chars: Vec<char> = literal.chars().collect();
    interpolations(&chars)
        .iter()
        .flat_map(|code| code.split(|c| !is_word(*c)))
        .filter(|word| word.first().is_some_and(|c| c.is_ascii_alphabetic() || *c == '_'))
        .map(|word| word.iter().collect())
        .collect()
}

/// The code of each `\(...)` of a string literal.
pub(crate) fn interpolation_codes(literal: &str) -> Vec<String> {
    let chars: Vec<char> = literal.chars().collect();
    interpolations(&chars).iter().map(|code| code.iter().collect()).collect()
}

/// Every run of operator characters inside each `\(...)` of a string literal.
pub(crate) fn interpolated_operators(literal: &str) -> Vec<String> {
    let chars: Vec<char> = literal.chars().collect();
    interpolations(&chars)
        .iter()
        .flat_map(|code| code.split(|c| !"/=-+!*%<>&|^~?.".contains(*c)))
        .filter(|run| !run.is_empty())
        .map(|run| run.iter().collect())
        .collect()
}

/// The code inside each `\(...)` of a string literal.
fn interpolations(chars: &[char]) -> Vec<&[char]> {
    let mut found = Vec::new();
    let hashes = raw_hashes(chars);
    let mut from = find_open(chars, 0, hashes);
    while let Some(open) = from {
        let start = open + hashes + 2;
        let end = closing(chars, start);
        found.push(&chars[start..end]);
        from = find_open(chars, end, hashes);
    }
    found
}

/// The next `\` that opens an interpolation of a literal delimited by `hashes` `#`.
fn find_open(chars: &[char], from: usize, hashes: usize) -> Option<usize> {
    (from..chars.len().saturating_sub(hashes + 1)).find(|&i| {
        chars[i] == '\\' && chars[i + 1..=i + hashes].iter().all(|c| *c == '#') && chars[i + hashes + 1] == '('
    })
}

fn closing(chars: &[char], start: usize) -> usize {
    let mut depth = 1;
    let mut index = start;
    while index < chars.len() && depth > 0 {
        match chars[index] {
            '(' => depth += 1,
            ')' => depth -= 1,
            _ => {}
        }
        index += 1;
    }
    if depth == 0 { index - 1 } else { chars.len() }
}

fn is_word(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_'
}

fn identifiers(chars: &[char]) -> Vec<String> {
    let mut found = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        let starts = (chars[i].is_ascii_alphabetic() || chars[i] == '_') && (i == 0 || !(is_word(chars[i - 1]) || matches!(chars[i - 1], '.' | '$')));
        if !starts {
            i += 1;
            continue;
        }
        let end = (i..chars.len()).find(|&j| !is_word(chars[j])).unwrap_or(chars.len());
        let after = (end..chars.len()).find(|&j| !chars[j].is_whitespace());
        if after.is_none_or(|j| chars[j] != ':') {
            found.push(chars[i..end].iter().collect());
        }
        i = end;
    }
    found
}

fn declared_in<'a>(node: &'a SyntaxNode, in_declaration: bool, into: &mut Vec<&'a SyntaxNode>) {
    let inside = in_declaration || DECLARING.contains(&node.kind.as_str());
    if inside && node.kind == IDENTIFIER {
        into.push(node);
    } else if PASSING.contains(&node.kind.as_str()) || DECLARING.contains(&node.kind.as_str()) {
        node.children.iter().for_each(|c| declared_in(c, inside, into));
    }
}

impl Walk {
    pub(super) fn if_statement(&mut self, node: &SyntaxNode) {
        self.open(ScopeKind::Block, node);
        node.children.iter().filter(|c| c.kind != "else_clause").for_each(|c| self.visit(c));
        self.close();
        node.children.iter().filter(|c| c.kind == "else_clause").for_each(|c| self.visit(c));
    }

    pub(super) fn expression(&mut self, node: &SyntaxNode) {
        let target = child(node, "prefix_expression");
        let operator = child(node, "binary_expressions").map(assignment).unwrap_or_default();
        match target {
            Some(target) if operator == "=" || COMPOUND.contains(&operator.as_str()) => {
                self.target(target, operator != "=");
                node.children.iter().filter(|c| *c != target).for_each(|c| self.visit(c));
            }
            _ => self.generic(node),
        }
    }

    fn target(&mut self, expression: &SyntaxNode, compound: bool) {
        let Some(name) = plain_name(expression) else {
            self.visit(expression);
            return;
        };
        if compound {
            self.read(name);
        }
        self.builder.reference(&text(name), name.span, ReferenceAccess::Write);
    }

    pub(super) fn primary(&mut self, node: &SyntaxNode) {
        match node.children.as_slice() {
            [only] if only.kind == IDENTIFIER => self.read(only),
            [only] if only.kind == "self_expression" && self.self_bound => {
                self.builder.reference("self", only.span, ReferenceAccess::Read);
            }
            _ => self.generic(node),
        }
    }

    pub(super) fn string_literal(&mut self, node: &SyntaxNode) {
        for name in interpolated_names(&text(node)) {
            self.builder.reference(&name, node.span, ReferenceAccess::Read);
        }
    }

    /// A name declared in one `#if` branch and again in a later one is read, so neither copy is
    /// reported unused.
    pub(super) fn conditional_block(&mut self, node: &SyntaxNode) {
        self.generic(node);
        let branches: Vec<Vec<&SyntaxNode>> = node
            .children
            .iter()
            .filter(|c| c.kind.ends_with("_directive_clause"))
            .map(|clause| {
                let mut names = Vec::new();
                clause.children.iter().for_each(|c| declared_in(c, false, &mut names));
                names
            })
            .collect();
        for index in 0..branches.len().saturating_sub(1) {
            let later: HashSet<String> = branches[index + 1..].iter().flatten().map(|name| text(name)).collect();
            for name in branches[index].iter().filter(|name| later.contains(&text(name))) {
                self.read(name);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{interpolated_names, interpolated_words};

    #[test]
    fn interpolations_read_their_free_names_only() {
        assert_eq!(interpolated_names(r#""a \(x) b \(f(y, label: z)) \(p.q) \(p .r)""#), ["x", "f", "y", "z", "p", "p"]);
        assert_eq!(interpolated_names(r#""\(a(b)) \($0)""#), ["a", "b"]);
        assert!(interpolated_names("\"plain\"").is_empty());
    }

    #[test]
    fn interpolated_words_include_members_and_labels() {
        assert_eq!(interpolated_words(r#""a \(Config.url(for: x)) b \(y)""#), ["Config", "url", "for", "x", "y"]);
        assert!(interpolated_words("\"plain\"").is_empty());
    }
}
