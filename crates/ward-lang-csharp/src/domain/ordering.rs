//! Ordering rules that compare one member or one directive with the ones before it, and the rule
//! for the trailing comma of a multi-line list. Each function lists the spans to report.

use crate::domain::syntax::{child, children, has_token, name_text, text};
use ward_analysis_api::domain::ir::{Span, SyntaxNode};

/// How open each access is, from the most open.
const ACCESS_PUBLIC: u8 = 0;
const ACCESS_INTERNAL: u8 = 1;
const ACCESS_PROTECTED_INTERNAL: u8 = 2;
const ACCESS_PROTECTED: u8 = 3;
const ACCESS_PRIVATE_PROTECTED: u8 = 4;
const ACCESS_PRIVATE: u8 = 5;

/// Every node at or below `root` that `keep` accepts, in source order.
fn nodes<'a>(root: &'a SyntaxNode, keep: &dyn Fn(&SyntaxNode) -> bool, found: &mut Vec<&'a SyntaxNode>) {
    if keep(root) {
        found.push(root);
    }
    root.children.iter().for_each(|node| nodes(node, keep, found));
}

fn all<'a>(root: &'a SyntaxNode, keep: &dyn Fn(&SyntaxNode) -> bool) -> Vec<&'a SyntaxNode> {
    let mut found = Vec::new();
    nodes(root, keep, &mut found);
    found
}

/// A member of a type body: its kind, how open its access is (0 is the most open), whether it is
/// static or read-only, and where it starts.
struct Member {
    kind: String,
    access: u8,
    is_static: bool,
    is_readonly: bool,
    span: Span,
}

fn member(wrapper: &SyntaxNode) -> Option<Member> {
    let core = child(wrapper, "member_body")?.children.first()?;
    let words: Vec<String> = children(wrapper, "modifier").map(text).collect();
    let has = |word: &str| words.iter().any(|w| w == word);
    let access = match (has("public"), has("internal"), has("protected"), has("private")) {
        (true, ..) => ACCESS_PUBLIC,
        (_, true, true, _) => ACCESS_PROTECTED_INTERNAL,
        (_, true, ..) => ACCESS_INTERNAL,
        (_, _, true, true) => ACCESS_PRIVATE_PROTECTED,
        (_, _, true, _) => ACCESS_PROTECTED,
        _ => ACCESS_PRIVATE,
    };
    Some(Member {
        kind: core.kind.to_string(),
        access,
        is_static: has("static"),
        is_readonly: has("readonly"),
        span: wrapper.span,
    })
}

/// The members of every type body, one list for each body.
fn bodies(root: &SyntaxNode) -> Vec<Vec<Member>> {
    all(root, &|node| node.kind == "class_body")
        .into_iter()
        .map(|body| children(body, "member_declaration").filter_map(member).collect())
        .collect()
}

/// The members that come after a member of the same kind for which `precedes` says they should
/// have come first.
fn out_of_place(root: &SyntaxNode, same_group: fn(&Member, &Member) -> bool, precedes: fn(&Member, &Member) -> bool) -> Vec<Span> {
    let mut found = Vec::new();
    for members in bodies(root) {
        for (at, later) in members.iter().enumerate() {
            let misplaced = members[..at].iter().any(|earlier| same_group(earlier, later) && precedes(later, earlier));
            if misplaced {
                found.push(later.span);
            }
        }
    }
    found
}

/// Members of one kind that sit in different access groups.
fn same_kind(earlier: &Member, later: &Member) -> bool {
    earlier.kind == later.kind
}

/// Members of one kind with the same access.
fn same_access(earlier: &Member, later: &Member) -> bool {
    same_kind(earlier, later) && earlier.access == later.access && earlier.kind != "constant_declaration"
}

/// Fields with the same access and the same static-ness.
fn same_field_group(earlier: &Member, later: &Member) -> bool {
    same_access(earlier, later) && earlier.kind == "field_declaration" && earlier.is_static == later.is_static
}

/// A member of one kind that is more open than an earlier member of that kind.
pub(super) fn member_access_order(root: &SyntaxNode) -> Vec<Span> {
    out_of_place(root, same_kind, |later, earlier| later.access < earlier.access)
}

/// A static member after an instance member of the same kind and access.
pub(super) fn static_member_order(root: &SyntaxNode) -> Vec<Span> {
    out_of_place(root, same_access, |later, earlier| later.is_static && !earlier.is_static)
}

/// A read-only field after a field that is not read-only, of the same access and static-ness.
pub(super) fn readonly_field_order(root: &SyntaxNode) -> Vec<Span> {
    out_of_place(root, same_field_group, |later, earlier| later.is_readonly && !earlier.is_readonly)
}

/// What a using directive imports.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Using {
    Namespace,
    Static,
    Alias,
}

/// A using directive: its group, the name it sorts by, and where it starts.
struct Directive {
    group: Using,
    name: String,
    span: Span,
}

fn directive(node: &SyntaxNode) -> Option<Directive> {
    let using = child(node, "using_directive")?;
    let (group, name) = if has_token(using, "=") {
        (Using::Alias, name_text(using))
    } else {
        let group = if has_token(using, "static") { Using::Static } else { Using::Namespace };
        (group, child(using, "namespace_or_type_name").map(text).unwrap_or_default())
    };
    Some(Directive { group, name, span: node.span })
}

/// The using directives of every namespace and of the file, one list for each.
fn directive_lists(root: &SyntaxNode) -> Vec<Vec<Directive>> {
    all(root, &|node| matches!(node.kind.as_str(), "compilation_unit" | "namespace_body"))
        .into_iter()
        .map(|scope| children(scope, "namespace_member_declaration").filter_map(directive).collect())
        .collect()
}

fn is_system(name: &str) -> bool {
    name == "System" || name.starts_with("System.")
}

/// The name split into lower-case parts, which is how directives are compared.
fn sort_key(name: &str) -> Vec<String> {
    name.split('.').map(str::to_lowercase).collect()
}

/// A directive of `group` whose name sorts before the previous directive of the same group, where
/// `System` names are a group of their own when `apart` is set.
fn unsorted(root: &SyntaxNode, group: Using, apart: bool) -> Vec<Span> {
    let mut found = Vec::new();
    for list in directive_lists(root) {
        let wanted: Vec<&Directive> = list.iter().filter(|d| d.group == group).collect();
        for (at, later) in wanted.iter().enumerate() {
            let before = wanted[..at].iter().rev().find(|d| !apart || is_system(&d.name) == is_system(&later.name));
            if before.is_some_and(|earlier| sort_key(&later.name) < sort_key(&earlier.name)) {
                found.push(later.span);
            }
        }
    }
    found
}

/// A namespace directive not in alphabetical order inside its group (`System` first, then others).
pub(super) fn using_namespace_order(root: &SyntaxNode) -> Vec<Span> {
    unsorted(root, Using::Namespace, true)
}

/// An alias directive not in alphabetical order.
pub(super) fn using_alias_order(root: &SyntaxNode) -> Vec<Span> {
    unsorted(root, Using::Alias, false)
}

/// A static directive not in alphabetical order.
pub(super) fn using_static_order(root: &SyntaxNode) -> Vec<Span> {
    unsorted(root, Using::Static, false)
}

/// A `System` namespace directive after a namespace directive of another name.
pub(super) fn system_using_after_other(root: &SyntaxNode) -> Vec<Span> {
    let mut found = Vec::new();
    for list in directive_lists(root) {
        let mut other_seen = false;
        for using in list.iter().filter(|d| d.group == Using::Namespace) {
            if is_system(&using.name) && other_seen {
                found.push(using.span);
            }
            other_seen |= !is_system(&using.name);
        }
    }
    found
}

/// A directive of `group` that comes before a directive of one of the `after` groups.
fn before_group(root: &SyntaxNode, group: Using, after: &[Using]) -> Vec<Span> {
    let mut found = Vec::new();
    for list in directive_lists(root) {
        for (at, using) in list.iter().enumerate() {
            if using.group == group && list[at + 1..].iter().any(|later| after.contains(&later.group)) {
                found.push(using.span);
            }
        }
    }
    found
}

/// An alias directive before a namespace or static directive.
pub(super) fn alias_using_before_others(root: &SyntaxNode) -> Vec<Span> {
    before_group(root, Using::Alias, &[Using::Namespace, Using::Static])
}

/// A static directive before a namespace directive.
pub(super) fn static_using_before_namespace(root: &SyntaxNode) -> Vec<Span> {
    before_group(root, Using::Static, &[Using::Namespace])
}

/// The statements that have a block as their body.
const BLOCK_OWNERS: [&str; 7] =
    ["if_statement", "while_statement", "for_statement", "foreach_statement", "do_statement", "lock_statement", "using_statement"];

fn opens_block(node: &SyntaxNode) -> bool {
    node.kind == "embedded_statement" && node.children.first().is_some_and(|first| first.kind == "block")
}

/// A comment between the head of a statement and the block that is its body.
pub(super) fn block_header_comment(root: &SyntaxNode) -> Vec<Span> {
    let mut found = Vec::new();
    for statement in all(root, &|node| BLOCK_OWNERS.contains(&node.kind.as_str())) {
        for (at, comment) in statement.children.iter().enumerate().filter(|(_, node)| node.kind == "comment") {
            let next = statement.children[at + 1..].iter().find(|node| node.kind != "comment");
            if next.is_some_and(opens_block) {
                found.push(comment.span);
            }
        }
    }
    found
}

/// Whether the closing brace of a braced list sits on a later line than the last element.
fn closes_below(close: &SyntaxNode, last: &SyntaxNode) -> bool {
    close.span.start_line() > last.span.end_line()
}

/// Whether the list inside `last` ends with a comma, as a switch expression's arms do.
fn ends_with_comma(last: &SyntaxNode) -> bool {
    last.kind == "','" || (last.kind == "switch_expression_arms" && last.children.last().is_some_and(|c| c.kind == "','"))
}

/// The closing brace of a multi-line initializer, enum body or switch expression whose last
/// element has no comma after it.
pub(super) fn missing_trailing_comma(root: &SyntaxNode) -> Vec<Span> {
    let braced = |node: &SyntaxNode| {
        matches!(node.kind.as_str(), "array_initializer" | "anonymous_object_initializer" | "enum_body")
            || node.children.iter().any(|c| c.kind == "switch_expression_arms")
    };
    all(root, &braced)
        .into_iter()
        .filter_map(|node| {
            let [.., last, close] = node.children.as_slice() else {
                return None;
            };
            let empty = last.kind == "'{'";
            (close.kind == "'}'" && !empty && closes_below(close, last) && !ends_with_comma(last)).then_some(close.span)
        })
        .collect()
}
