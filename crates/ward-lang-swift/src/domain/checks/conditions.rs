//! Checks of repeated conditions, dictionary keys and SwiftLint commands.
use super::trees::{child, children, compact, descendants, leaves, token};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::LazyLock;
use ward_analysis_api::domain::ir::{Span, SyntaxNode};
use ward_analysis_engine::domain::regex::JavaRegex;

/// Nodes that bracket what they hold, so a closure inside them is not read as the statement's body.
const BRACKETS: &[&str] = &[
    "function_call_argument_clause",
    "parenthesized_expression",
    "tuple_expression",
    "array_literal",
    "dictionary_literal",
    "string_literal",
    "code_block",
    // the index of a subscript
    "expression_list",
    "function_call_argument_list",
];

/// `swift-control-statement`: the condition or subject of an `if`, `while`, `guard` or `switch`
/// statement wrapped in parentheses that the parser does not need.
#[must_use]
pub fn control_statement(root: &SyntaxNode) -> Vec<Span> {
    ["if_statement", "while_statement", "guard_statement", "switch_statement"]
        .iter()
        .flat_map(|kind| descendants(root, kind))
        .filter(|statement| statement.children.get(1).is_some_and(removable_parentheses))
        .map(|statement| statement.span)
        .collect()
}

/// `swift-unnecessary-parentheses`: a condition wrapped in parentheses that the parser does not need.
#[must_use]
pub fn unnecessary_parentheses(root: &SyntaxNode) -> Vec<Span> {
    descendants(root, "condition")
        .into_iter()
        .filter(|condition| removable_parentheses(condition))
        .map(|condition| condition.span)
        .collect()
}

/// Whether `node` is only a parenthesized expression whose parentheses can go. Those around a
/// closure that no other bracket holds stay: without them its brace starts the statement's body.
fn removable_parentheses(node: &SyntaxNode) -> bool {
    let mut inner = node;
    while inner.kind != "parenthesized_expression" {
        match inner.children.iter().as_slice() {
            [only] => inner = only,
            _ => return false,
        }
    }
    !exposes_closure(inner)
}

fn exposes_closure(node: &SyntaxNode) -> bool {
    node.children.iter().any(|child| {
        child.kind == "closure_expression" || (!BRACKETS.contains(&child.kind.as_str()) && exposes_closure(child))
    })
}

/// `swift-duplicate-conditions`: links of one `if`/`else if` chain with the same set of
/// conditions, and switch case items with the same pattern and `where` clause.
#[must_use]
pub fn duplicate_conditions(root: &SyntaxNode) -> Vec<Span> {
    let mut found = Vec::new();
    chains(root, false, &mut found);
    found
}

fn chains(node: &SyntaxNode, else_if: bool, found: &mut Vec<Span>) {
    if node.kind == "if_statement" && !else_if {
        let mut groups: Vec<(BTreeSet<String>, Vec<Span>)> = Vec::new();
        let mut link = Some(node);
        while let Some(current) = link {
            if let Some(list) = child(current, "condition_list") {
                let key: BTreeSet<String> = list
                    .children
                    .iter()
                    .filter(|c| c.kind == "condition")
                    .map(compact)
                    .collect();
                push_group(&mut groups, key, list.span);
            }
            link = child(current, "else_clause").and_then(|clause| child(clause, "if_statement"));
        }
        report(groups, found);
    }
    if node.kind == "switch_statement" {
        let mut groups: Vec<(String, Vec<Span>)> = Vec::new();
        node.children
            .iter()
            .for_each(|child| case_items(child, &mut groups));
        report(groups, found);
    }
    for child in &node.children {
        chains(
            child,
            node.kind == "else_clause" && child.kind == "if_statement",
            found,
        );
    }
}

fn push_group<K: PartialEq>(groups: &mut Vec<(K, Vec<Span>)>, key: K, span: Span) {
    match groups.iter_mut().find(|(k, _)| *k == key) {
        Some((_, spans)) => spans.push(span),
        None => groups.push((key, vec![span])),
    }
}

fn report<K>(groups: Vec<(K, Vec<Span>)>, found: &mut Vec<Span>) {
    found.extend(
        groups
            .into_iter()
            .filter(|(_, s)| s.len() > 1)
            .flat_map(|(_, s)| s),
    );
}

fn case_items(node: &SyntaxNode, groups: &mut Vec<(String, Vec<Span>)>) {
    let container = matches!(
        node.kind.as_str(),
        "switch_cases" | "switch_case" | "case_label" | "case_item_list" | "switch_statement"
    );
    if !container {
        return;
    }
    if node.kind == "case_item_list"
        && let Some(pattern) = child(node, "pattern")
    {
        let key = compact(pattern) + &child(node, "where_clause").map(compact).unwrap_or_default();
        push_group(groups, key, node.span);
    }
    node.children
        .iter()
        .for_each(|child| case_items(child, groups));
}

static SIMPLE_KEY: LazyLock<Option<JavaRegex>> = LazyLock::new(|| {
    JavaRegex::new(r#""[^"]*"|[-+]?[0-9][0-9._]*|\.?[A-Za-z_][A-Za-z0-9_.]*"#).ok()
});

/// `swift-duplicated-dictionary-key`: a simple key written twice in one dictionary literal, unless
/// the literal initializes a binding annotated with another type.
#[must_use]
pub fn duplicated_dictionary_key(root: &SyntaxNode) -> Vec<Span> {
    let retyped: Vec<Span> = descendants(root, "pattern_initializer")
        .into_iter()
        .filter(|binding| annotated_as_other_type(binding))
        .filter_map(|binding| {
            let expression = child(child(binding, "initializer")?, "expression")?;
            only_literal(expression).map(|literal| literal.span)
        })
        .collect();
    let mut found = Vec::new();
    for literal in descendants(root, "dictionary_literal") {
        if retyped.contains(&literal.span) {
            continue;
        }
        let mut keys = Vec::new();
        dictionary_keys(literal, &mut keys);
        let mut seen = BTreeSet::new();
        for key in keys {
            let text = compact(key);
            let simple = SIMPLE_KEY.as_ref().is_some_and(|r| r.is_whole_match(&text));
            if simple && !seen.insert(text) {
                found.push(key.span);
            }
        }
    }
    found
}

fn only_literal(expression: &SyntaxNode) -> Option<&SyntaxNode> {
    let mut node = expression;
    while node.kind != "dictionary_literal" && node.children.len() == 1 {
        node = &node.children[0];
    }
    (node.kind == "dictionary_literal").then_some(node)
}

fn annotated_as_other_type(binding: &SyntaxNode) -> bool {
    let Some(annotation) = child(binding, "pattern").and_then(|p| child(p, "type_annotation"))
    else {
        return false;
    };
    if descendants(annotation, "type_identifier").is_empty() {
        return false;
    }
    let text = compact(annotation);
    !text.starts_with(":[")
        && !text.starts_with(":Dictionary<")
        && !text.starts_with(":Dictionary?")
        && text != ":Dictionary"
}

fn dictionary_keys<'a>(node: &'a SyntaxNode, keys: &mut Vec<&'a SyntaxNode>) {
    for node in &node.children {
        if node.kind == "dictionary_literal_item" {
            keys.extend(child(node, "expression"));
        } else if node.kind == "dictionary_literal_items" {
            dictionary_keys(node, keys);
        }
    }
}

/// Groups of `COMMAND`: the optional `:this`/`:next`/`:previous` scope and the rule list.
const SCOPE_GROUP: usize = 3;
const RULES_GROUP: usize = 4;
/// Operands of `x != nil && x is T`: the value, the nil check, the `&&` operand and the type test.
const NIL_CHECK_OPERANDS: usize = 4;

static COMMAND: LazyLock<Option<JavaRegex>> = LazyLock::new(|| {
    JavaRegex::new(r"^//\s*swiftlint:(disable|enable)(:(this|next|previous))?\s+(.*)$").ok()
});
static IDENTIFIER: LazyLock<Option<JavaRegex>> =
    LazyLock::new(|| JavaRegex::new("[A-Za-z0-9_]+").ok());

/// `swift-blanket-disable-command`: a rule disabled twice, enabled without being disabled, or
/// disabled and never enabled again.
#[must_use]
pub fn blanket_disable_command(root: &SyntaxNode) -> Vec<Span> {
    let mut comments = descendants(root, "comment");
    comments.sort_by_key(|comment| comment.span.start_offset());
    let mut disabled: BTreeMap<String, Span> = BTreeMap::new();
    let mut found = Vec::new();
    let (Some(command), Some(identifier)) = (COMMAND.as_ref(), IDENTIFIER.as_ref()) else {
        return found;
    };
    for comment in comments {
        let text = token(comment).unwrap_or_default();
        let Some(captures) = command.whole_captures(text) else {
            continue;
        };
        if captures.get(SCOPE_GROUP).is_some() {
            continue;
        }
        let disable = captures.text(1) == "disable";
        // the offsets of the regex are code points, not bytes
        let chars: Vec<char> = text.chars().collect();
        let (rules_start, _) = captures.range(RULES_GROUP).unwrap_or((chars.len(), chars.len()));
        let tail: String = chars[rules_start..].iter().collect();
        for (start, end) in identifier.find_all(&tail) {
            let rule: String = chars[rules_start + start..rules_start + end]
                .iter()
                .collect();
            let index: usize = chars[..rules_start + start]
                .iter()
                .map(|c| c.len_utf16())
                .sum();
            let span = written(comment.span, index);
            if disable {
                if disabled.contains_key(&rule) {
                    found.push(span);
                }
                disabled.insert(rule, span);
            } else if disabled.remove(&rule).is_none() {
                found.push(span);
            }
        }
    }
    found.extend(disabled.into_values());
    found
}

fn written(start: Span, index: usize) -> Span {
    let column = start.start_column() + index;
    let offset = start.start_offset() + index;
    Span::new(
        start.start_line(),
        column,
        start.start_line(),
        column,
        offset,
        offset,
    )
    .unwrap_or(start)
}

/// One operand of a flat operator sequence, with the operator in front of it (empty for the first).
struct Operand<'a> {
    operator: String,
    text: String,
    node: &'a SyntaxNode,
}

fn operands(expression: &SyntaxNode) -> Option<Vec<Operand<'_>>> {
    let first = child(expression, "prefix_expression")?;
    let mut items = vec![Operand { operator: String::new(), text: compact(first), node: first }];
    for part in children(child(expression, "binary_expressions")?, "binary_expression") {
        let item = match child(part, "type_casting_operator") {
            Some(cast) => Operand { operator: leaves(cast).first().copied().and_then(token)?.to_owned(), text: String::new(), node: part },
            None => Operand { operator: compact(child(part, "binary_operator")?), text: compact(child(part, "prefix_expression")?), node: part },
        };
        items.push(item);
    }
    Some(items)
}

/// `swift-unnecessary-nil-check-with-type-test`: `x != nil && x is T`, where the type test is
/// already false for `nil`.
#[must_use]
pub fn unnecessary_nil_check_with_type_test(root: &SyntaxNode) -> Vec<Span> {
    let expressions = std::iter::once(root).filter(|node| node.kind == "expression").chain(descendants(root, "expression"));
    expressions.filter_map(operands).flat_map(nil_checks_before_type_tests).collect()
}

fn nil_checks_before_type_tests(items: Vec<Operand<'_>>) -> Vec<Span> {
    items
        .windows(NIL_CHECK_OPERANDS)
        .filter(|window| {
            let [before, check, joined, test] = window else { return false };
            check.operator == "!=" && check.text == "nil" && joined.operator == "&&" && joined.text == before.text && test.operator == "is"
        })
        .map(|window| window[1].node.span)
        .collect()
}
