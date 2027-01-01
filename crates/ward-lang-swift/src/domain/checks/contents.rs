//! `swift-type-contents-order`, as `SwiftTypeContentsOrderCheck` finds it: a member of a type body
//! that comes after a member of a later content kind (cases, aliases, nested types, properties,
//! initializers, methods, subscripts, deinitializer). The classification is `SwiftTypeMember` and
//! the head helpers `SwiftDeclarationHeads`.
use super::trees::{attribute_name, child, compact, token};
use ward_analysis_api::domain::ir::{Span, SyntaxNode};

/// The content kinds in the order a type should list them, with the label of each.
const CONTENTS: [&str; 14] = [
    "case",
    "type alias",
    "nested type",
    "type property",
    "instance property",
    "inspectable property",
    "outlet",
    "initializer",
    "type method",
    "view life-cycle method",
    "action",
    "method",
    "subscript",
    "deinitializer",
];
const CASE: usize = 0;
const TYPE_ALIAS: usize = 1;
const SUBTYPE: usize = 2;
const TYPE_PROPERTY: usize = 3;
const INSTANCE_PROPERTY: usize = 4;
const IB_INSPECTABLE: usize = 5;
const IB_OUTLET: usize = 6;
const INITIALIZER: usize = 7;
const TYPE_METHOD: usize = 8;
const LIFE_CYCLE: usize = 9;
const ACTION: usize = 10;
const OTHER_METHOD: usize = 11;
const SUBSCRIPT: usize = 12;
const DEINITIALIZER: usize = 13;

const STATIC: &[&str] = &["static", "class"];
const PROPERTY_KEYWORDS: &[&str] = &["var", "let"];
const FUNC: &[&str] = &["func"];
const LIFE_CYCLE_NAMES: [&str; 11] = [
    "loadView",
    "loadViewIfNeeded",
    "viewIsAppearing",
    "viewDidLoad",
    "viewWillAppear",
    "viewWillLayoutSubviews",
    "viewDidLayoutSubviews",
    "viewDidAppear",
    "viewWillDisappear",
    "viewDidDisappear",
    "willMove",
];

/// A classified member: its content kind and the token a finding points at.
struct Member<'a> {
    content: usize,
    at: &'a SyntaxNode,
}

/// The finder of the rule; the value names the misplaced member's kind and the later kind declared above it.
#[must_use]
pub fn type_contents_order(root: &SyntaxNode) -> Vec<(Span, String)> {
    let mut found = Vec::new();
    visit(root, &mut found);
    found
}

fn visit(node: &SyntaxNode, found: &mut Vec<(Span, String)>) {
    let bodies = ["class_body", "struct_body", "extension_body", "protocol_body", "union_style_enum", "raw_value_style_enum"];
    if bodies.contains(&node.kind.as_str()) {
        let mut members = Vec::new();
        collect(node, &mut members);
        misplaced(&members, found);
    }
    node.children.iter().for_each(|child| visit(child, found));
}

fn collect<'a>(parent: &'a SyntaxNode, members: &mut Vec<Member<'a>>) {
    for child in &parent.children {
        match child.kind.as_str() {
            "class_member" | "struct_member" | "extension_member" | "protocol_member" | "union_style_enum_member" | "raw_value_style_enum_member" => {
                members.extend(classify(child));
            }
            "union_style_enum_members" | "raw_value_style_enum_members" => collect(child, members),
            _ => {}
        }
    }
}

/// The members outside the longest run that is already in order are misplaced (the fewest to move,
/// the earlier of equal runs kept): the finding sits on each and names the kind to put it before or
/// after.
fn misplaced(members: &[Member<'_>], found: &mut Vec<(Span, String)>) {
    let kept = longest_ordered(members);
    for (index, member) in members.iter().enumerate().filter(|(index, _)| !kept[*index]) {
        found.push((member.at.span, advice(members, &kept, index)));
    }
}

/// Which members belong to the longest run of non-decreasing content kinds, the earliest such run.
fn longest_ordered(members: &[Member<'_>]) -> Vec<bool> {
    let mut length = vec![1_usize; members.len()];
    let mut before: Vec<Option<usize>> = vec![None; members.len()];
    for at in 0..members.len() {
        for earlier in 0..at {
            if members[earlier].content <= members[at].content && length[earlier] + 1 > length[at] {
                length[at] = length[earlier] + 1;
                before[at] = Some(earlier);
            }
        }
    }
    let mut kept = vec![false; members.len()];
    let mut end = (0..members.len()).fold(None, |best: Option<usize>, at| best.filter(|best| length[*best] >= length[at]).or(Some(at)));
    while let Some(at) = end {
        kept[at] = true;
        end = before[at];
    }
    kept
}

/// What a misplaced member should move past: the nearest kept member above it of a later kind, or
/// else the nearest kept member below it of an earlier kind.
fn advice(members: &[Member<'_>], kept: &[bool], index: usize) -> String {
    let own = members[index].content;
    let kept_at = |at: &usize| kept[*at];
    let above = (0..index).rev().filter(kept_at).find(|at| members[*at].content > own);
    if let Some(above) = above {
        return format!("{} should be declared before the {} above", CONTENTS[own], CONTENTS[members[above].content]);
    }
    let below = (index + 1..members.len()).filter(kept_at).find(|at| members[*at].content < own);
    below.map_or_else(String::new, |below| format!("{} should be declared after the {} below", CONTENTS[own], CONTENTS[members[below].content]))
}

fn classify(member: &SyntaxNode) -> Option<Member<'_>> {
    let mut declaration = member.children.first().unwrap_or(member);
    while matches!(declaration.kind.as_str(), "declaration" | "protocol_member_declaration")
        && let Some(first) = declaration.children.first()
    {
        declaration = first;
    }
    match declaration.kind.as_str() {
        "union_style_enum_case_clause" | "raw_value_style_enum_case_clause" => keyword(CASE, declaration, &["case"]),
        "typealias_declaration" | "protocol_associated_type_declaration" => keyword(TYPE_ALIAS, declaration, &["typealias", "associatedtype"]),
        "class_declaration" | "struct_declaration" | "enum_declaration" | "protocol_declaration" | "extension_declaration" => {
            keyword(SUBTYPE, declaration, &["class", "actor", "struct", "enum", "protocol", "extension"])
        }
        "variable_declaration" | "constant_declaration" | "protocol_property_declaration" => property(declaration),
        "function_declaration" | "protocol_method_declaration" => method(declaration),
        "initializer_declaration" | "protocol_initializer_declaration" => keyword(INITIALIZER, declaration, &["init"]),
        "subscript_declaration" | "protocol_subscript_declaration" => keyword(SUBSCRIPT, declaration, &["subscript"]),
        "deinitializer_declaration" => keyword(DEINITIALIZER, declaration, &["deinit"]),
        _ => None,
    }
}

fn property(declaration: &SyntaxNode) -> Option<Member<'_>> {
    let head = head(declaration);
    if let Some(at) = first_token(head, STATIC, PROPERTY_KEYWORDS) {
        return Some(Member { content: TYPE_PROPERTY, at });
    }
    let content = if has_attribute(head, "IBOutlet") {
        IB_OUTLET
    } else if has_attribute(head, "IBInspectable") {
        IB_INSPECTABLE
    } else {
        INSTANCE_PROPERTY
    };
    keyword(content, head, PROPERTY_KEYWORDS)
}

fn method(declaration: &SyntaxNode) -> Option<Member<'_>> {
    let head = head(declaration);
    if let Some(at) = first_token(head, STATIC, FUNC) {
        return Some(Member { content: TYPE_METHOD, at });
    }
    let content = if child(declaration, "function_name").is_some_and(|name| LIFE_CYCLE_NAMES.contains(&compact(name).as_str())) {
        LIFE_CYCLE
    } else if has_attribute(head, "IBAction") || has_attribute(head, "IBSegueAction") {
        ACTION
    } else {
        OTHER_METHOD
    };
    keyword(content, head, FUNC)
}

fn keyword<'a>(content: usize, node: &'a SyntaxNode, keywords: &[&str]) -> Option<Member<'a>> {
    first_token(node, keywords, &[]).map(|at| Member { content, at })
}

/// The `_head` child of a declaration, or the declaration itself.
fn head(declaration: &SyntaxNode) -> &SyntaxNode {
    declaration.children.iter().find(|child| child.kind.ends_with("_head")).unwrap_or(declaration)
}

fn has_attribute(head: &SyntaxNode, name: &str) -> bool {
    child(head, "attributes").is_some_and(|attributes| {
        attributes
            .children
            .iter()
            .filter(|c| c.kind == "attribute")
            .any(|attribute| child(attribute, "attribute_name").is_some_and(|found| attribute_name(found) == name))
    })
}

/// The first token in `wanted`, attributes skipped, unless a token in `stop` comes first.
fn first_token<'a>(node: &'a SyntaxNode, wanted: &[&str], stop: &[&str]) -> Option<&'a SyntaxNode> {
    if node.children.is_empty() {
        return token(node).filter(|text| wanted.contains(text)).map(|_| node);
    }
    for child in node.children.iter().filter(|child| child.kind != "attributes") {
        if child.children.is_empty() && token(child).is_some_and(|text| stop.contains(&text)) {
            return None;
        }
        if let Some(found) = first_token(child, wanted, stop) {
            return Some(found);
        }
    }
    None
}
