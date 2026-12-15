//! Checks of enum case order, closing braces and closure signatures.
use super::trees::{child, compact, descendants, leaves, token};
use std::cmp::Ordering;
use ward_analysis_api::domain::ir::{Span, SyntaxNode};

/// `swift-sorted-enum-cases`: enum case names out of alphabetical order, in a clause and across
/// clauses, in an enum that is not `@frozen`.
#[must_use]
pub fn sorted_enum_cases(root: &SyntaxNode) -> Vec<Span> {
    let mut found = Vec::new();
    for enumeration in descendants(root, "enum_declaration") {
        if !frozen(enumeration) && !implicit_integer_raw_values(enumeration) {
            check_enum(enumeration, &mut found);
        }
    }
    found
}

fn frozen(enumeration: &SyntaxNode) -> bool {
    for leaf in leaves(enumeration) {
        match token(leaf) {
            Some("enum") => return false,
            Some("frozen") => return true,
            _ => {}
        }
    }
    false
}

const INTEGER_TYPES: [&str; 10] = [
    "Int", "Int8", "Int16", "Int32", "Int64", "UInt", "UInt8", "UInt16", "UInt32", "UInt64",
];

/// An integer-backed enum with a case that has no explicit raw value: the declaration order gives the
/// raw values, so sorting the cases would change them.
fn implicit_integer_raw_values(enumeration: &SyntaxNode) -> bool {
    let integer = descendants(enumeration, "type_inheritance_clause").first().is_some_and(|clause| {
        leaves(clause)
            .into_iter()
            .any(|leaf| token(leaf).is_some_and(|text| INTEGER_TYPES.contains(&text)))
    });
    integer
        && (!descendants(enumeration, "union_style_enum_case").is_empty()
            || descendants(enumeration, "raw_value_style_enum_case")
            .into_iter()
            .any(|case| child(case, "raw_value_assignment").is_none()))
}

fn check_enum(enumeration: &SyntaxNode, found: &mut Vec<Span>) {
    let mut clauses = Vec::new();
    collect_clauses(enumeration, &mut clauses);
    let mut firsts = Vec::new();
    let mut owners = Vec::new();
    for clause in clauses {
        let names = descendants(clause, "enum_case_name");
        report_unsorted(&names, &names, found);
        if let Some(first) = names.first() {
            firsts.push(*first);
            owners.push(clause);
        }
    }
    report_unsorted(&firsts, &owners, found);
}

fn report_unsorted(names: &[&SyntaxNode], targets: &[&SyntaxNode], found: &mut Vec<Span>) {
    let keys: Vec<String> = names.iter().map(|name| compact(name)).collect();
    let mut order: Vec<usize> = (0..names.len()).collect();
    order.sort_by(|&a, &b| case_insensitive(&keys[a], &keys[b]));
    for (index, sorted) in order.into_iter().enumerate() {
        if index != sorted {
            found.push(targets[index].span);
        }
    }
}

/// `String.CASE_INSENSITIVE_ORDER`: per character, upper case then lower case.
fn case_insensitive(left: &str, right: &str) -> Ordering {
    let fold = |c: char| c.to_uppercase().flat_map(char::to_lowercase);
    left.chars()
        .flat_map(fold)
        .cmp(right.chars().flat_map(fold))
}

fn collect_clauses<'a>(node: &'a SyntaxNode, out: &mut Vec<&'a SyntaxNode>) {
    for child in &node.children {
        if child.kind.ends_with("_case_clause") {
            out.push(child);
        } else if child.kind != "enum_declaration" {
            collect_clauses(child, out);
        }
    }
}

/// `swift-right-curly`: an `else` or `catch` clause on a line after the `}` it follows.
#[must_use]
pub fn right_curly(root: &SyntaxNode) -> Vec<Span> {
    let leaves = leaves(root);
    let mut found: Vec<Span> = ["else_clause", "catch_clause"]
        .into_iter()
        .flat_map(|kind| descendants(root, kind))
        .filter(|clause| {
            let start = clause.span.start_offset();
            leaves
                .iter()
                .position(|leaf| leaf.span.start_offset() == start)
                .is_some_and(|index| {
                    index > 0 && {
                        let previous = leaves[index - 1];
                        token(previous) == Some("}")
                            && previous.span.end_line() < clause.span.start_line()
                    }
                })
        })
        .map(|clause| clause.span)
        .collect();
    found.sort_by_key(Span::start_offset);
    found
}

/// `swift-closure-parameter-position`: a closure signature that starts on a later line than its
/// closure, reported at the start of the signature's line.
#[must_use]
pub fn closure_parameter_position(root: &SyntaxNode) -> Vec<Span> {
    let mut found: Vec<Span> = descendants(root, "closure_expression")
        .into_iter()
        .filter_map(|closure| {
            child(closure, "closure_signature")
                .filter(|signature| signature.span.start_line() > closure.span.start_line())
        })
        .map(|signature| {
            let start = signature.span;
            let offset = start.start_offset() - (start.start_column() - 1);
            Span::new(start.start_line(), 1, start.start_line(), 1, offset, offset).unwrap_or(start)
        })
        .collect();
    found.sort_by_key(Span::start_offset);
    found
}

/// `swift-deployment-target`: an availability check or attribute whose platform version the
/// deployment target of that platform always satisfies.
pub struct DeploymentTarget {
    /// The rule's message.
    pub message: String,
    /// The deployment target per platform name (`iOS`, `macOS`, `tvOS`, `watchOS`).
    pub targets: std::collections::BTreeMap<String, String>,
}

impl DeploymentTarget {
    /// The places the check reports.
    #[must_use]
    pub fn find(&self, root: &SyntaxNode) -> Vec<Span> {
        let mut found = Vec::new();
        for (kind, prefix) in [
            ("availability_condition", "#available("),
            ("availability_condition", "#unavailable("),
            ("attribute", "@available("),
        ] {
            for node in descendants(root, kind) {
                let text: String = compact(node)
                    .chars()
                    .filter(|c| !c.is_whitespace())
                    .collect();
                let Some(arguments) = text.strip_prefix(prefix).and_then(|t| t.strip_suffix(')'))
                else {
                    continue;
                };
                for argument in arguments.split(',') {
                    if self.satisfied(argument) {
                        found.push(node.span);
                    }
                }
            }
        }
        found
    }

    fn satisfied(&self, argument: &str) -> bool {
        let split = argument
            .find(|c: char| c.is_ascii_digit())
            .unwrap_or(argument.len());
        let (platform, version) = argument.split_at(split);
        let plain = !platform.is_empty() && platform.chars().all(|c| c.is_ascii_alphabetic());
        plain
            && is_version(version)
            && self
                .targets
                .get(platform)
                .is_some_and(|target| is_version(target) && compare(version, target).is_le())
    }
}

/// `[0-9][0-9.]*`
fn is_version(text: &str) -> bool {
    text.starts_with(|c: char| c.is_ascii_digit())
        && text.chars().all(|c| c.is_ascii_digit() || c == '.')
}

fn compare(left: &str, right: &str) -> Ordering {
    // Java's `split("\\.")` drops trailing empty parts and `Integer.parseInt` fails on an empty
    // inner part; an empty part counts as 0 here.
    let parts = |text: &str| -> Vec<u64> {
        let mut parts: Vec<&str> = text.split('.').collect();
        while parts.last() == Some(&"") {
            parts.pop();
        }
        parts
            .into_iter()
            .map(|part| part.parse().unwrap_or(0))
            .collect()
    };
    let (a, b) = (parts(left), parts(right));
    (0..a.len().max(b.len()))
        .map(|i| {
            a.get(i)
                .copied()
                .unwrap_or(0)
                .cmp(&b.get(i).copied().unwrap_or(0))
        })
        .find(|order| order.is_ne())
        .unwrap_or(Ordering::Equal)
}

impl ward_analysis_engine::domain::check::RuleCheck for DeploymentTarget {
    fn matches(
        &self,
        root: &SyntaxNode,
        _unit: &ward_analysis_api::domain::ir::SourceUnit,
    ) -> Vec<ward_analysis_engine::domain::rule::RuleMatch> {
        self.find(root)
            .into_iter()
            .map(|span| {
                ward_analysis_engine::domain::rule::RuleMatch::at(span, self.message.clone())
            })
            .collect()
    }
}

/// `swift-parameter-alignment`: a parameter on a later line of a function or initializer header
/// that does not start in the column of the first parameter.
#[must_use]
pub fn parameter_alignment(root: &SyntaxNode) -> Vec<Span> {
    let mut found = Vec::new();
    for kind in ["function_declaration", "initializer_declaration"] {
        for function in std::iter::once(root).filter(|node| node.kind == kind).chain(descendants(root, kind)) {
            let mut parameters = Vec::new();
            header_parameters(function, &mut parameters);
            let Some(first) = parameters.first().map(|p| p.span.start_column()) else {
                continue;
            };
            for pair in parameters.windows(2) {
                let (previous, parameter) = (pair[0].span, pair[1].span);
                if parameter.start_line() != previous.start_line() && parameter.start_column() != first {
                    found.push(parameter);
                }
            }
        }
    }
    found.sort_by_key(Span::start_offset);
    found
}

fn header_parameters<'a>(node: &'a SyntaxNode, out: &mut Vec<&'a SyntaxNode>) {
    for child in &node.children {
        if child.kind == "parameter" {
            out.push(child);
        } else if !matches!(child.kind.as_str(), "function_body" | "initializer_body" | "code_block") {
            header_parameters(child, out);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{case_insensitive, compare};
    use std::cmp::Ordering;

    #[test]
    fn compares_versions_by_numeric_parts() {
        assert_eq!(compare("13", "13.0"), Ordering::Equal);
        assert_eq!(compare("12.4", "13"), Ordering::Less);
        assert_eq!(compare("10.15", "10.9"), Ordering::Greater);
    }

    #[test]
    fn orders_names_ignoring_case() {
        assert_eq!(case_insensitive("apple", "Banana"), Ordering::Less);
        assert_eq!(case_insensitive("B", "a"), Ordering::Greater);
    }
}
