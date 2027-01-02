//! Checks of protocol buffer code the types show to be wrong: a null test of a message getter, a
//! Truth assertion that ignores fields of mixed descriptors, and a oneof read in another case.
use crate::domain::checks::calls::call_match::call_arguments;
use crate::domain::checks::finder_checks::{Hit, TypedHitFind, all_descendants};
use crate::domain::checks::type_compat::{EXPRESSION, expressions, receiver_of};
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_api::domain::types::{CallTarget, FactKind, UnitTypeFacts};
use ward_analysis_engine::domain::check::{text, visits};
use ward_analysis_engine::domain::rule::FactNeed;

const MESSAGES: [&str; 4] = [
    "com.google.protobuf.MessageLiteOrBuilder",
    "com.google.protobuf.MessageOrBuilder",
    "com.google.protobuf.MessageLite",
    "com.google.protobuf.Message",
];
const TRUTH: &str = "com.google.common.truth.extensions.proto.";
const GENERATED: [&str; 3] = [
    "com.google.protobuf.GeneratedMessage",
    "com.google.protobuf.GeneratedMessageV3",
    "com.google.protobuf.GeneratedMessageLite",
];

/// What the proto checks read.
#[must_use]
pub fn need() -> FactNeed {
    FactNeed::of(
        &[EXPRESSION, "statement"],
        &[FactKind::Call, FactKind::Type, FactKind::Shape, FactKind::Members],
    )
}

fn ancestors_include(node: &SyntaxNode, types: &UnitTypeFacts, names: &[&str]) -> bool {
    types
        .members_of(&node.span)
        .is_some_and(|m| m.ancestors.iter().any(|a| names.contains(&a.name.as_str())))
}

/// `message.getX() == null` where `getX` returns a message that is never null.
pub fn proto_null_comparison() -> TypedHitFind {
    Box::new(|root, types| {
        expressions(root)
            .into_iter()
            .filter_map(|comparison| {
                let name = null_tested_getter(comparison, types)?;
                Some(Hit::with(comparison.span, name))
            })
            .collect()
    })
}

fn null_tested_getter(comparison: &SyntaxNode, types: &UnitTypeFacts) -> Option<String> {
    let [left, op, right] = comparison.children.as_slice() else {
        return None;
    };
    if !matches!(op.kind.as_str(), "'=='" | "'!='") {
        return None;
    }
    let (null_right, null_left) = (text(right) == "null", text(left) == "null");
    if null_right == null_left {
        return None;
    }
    let call = if null_right { left } else { right };
    let target = types.call_target(&call.span)?;
    let getter = !target.is_static
        && target.name.starts_with("get")
        && target.return_type.as_ref().is_some_and(|t| !t.primitive);
    let proto = receiver_of(call).is_some_and(|r| ancestors_include(r, types, &MESSAGES));
    (getter && proto).then(|| target.name.clone())
}

/// `assertThat(a).ignoringFields(B.X, C.Y)` over fields of different message types.
pub fn proto_truth_mixed_descriptors() -> crate::domain::checks::finder_checks::TypedFind {
    Box::new(|root, types| {
        expressions(root)
            .into_iter()
            .filter(|call| text(call).ends_with(')') && mixed(call, types))
            .map(|call| call.span)
            .collect()
    })
}

fn mixed(call: &SyntaxNode, types: &UnitTypeFacts) -> bool {
    let ignoring = types.call_target(&call.span).is_some_and(|t| {
        t.name == "ignoringFields"
            && t.declaring_type.as_ref().is_some_and(|d| {
                d.name == format!("{TRUTH}ProtoFluentAssertion")
                    || d.name == format!("{TRUTH}ProtoSubject")
            })
    });
    if !ignoring {
        return false;
    }
    let mut owners: Vec<String> = Vec::new();
    for argument in call_arguments(call) {
        if let Some(owner) = owner(argument, types).filter(|o| !owners.contains(o)) {
            owners.push(owner);
        }
    }
    match owners.as_slice() {
        [] => false,
        [only] => subject_differs(call, only, types),
        _ => true,
    }
}

fn owner(argument: &SyntaxNode, types: &UnitTypeFacts) -> Option<String> {
    let qualifier = argument.children.first().filter(|q| q.kind == EXPRESSION)?;
    let ty = types.type_of(&qualifier.span)?;
    ancestors_include(qualifier, types, &["com.google.protobuf.Message"]).then(|| ty.name.clone())
}

fn subject_differs(call: &SyntaxNode, owner: &str, types: &UnitTypeFacts) -> bool {
    let mut node = call;
    while let Some(first) = node.children.first().filter(|c| c.kind == EXPRESSION) {
        node = first;
        let arguments = call_arguments(node);
        if types.call_target(&node.span).is_some_and(is_assert_that) && arguments.len() == 1 {
            return generated_other_than(arguments[0], owner, types);
        }
    }
    false
}

fn is_assert_that(target: &CallTarget) -> bool {
    target.is_static
        && target.name == "assertThat"
        && target
            .declaring_type
            .as_ref()
            .is_some_and(|t| t.name == format!("{TRUTH}ProtoTruth"))
}

fn generated_other_than(subject: &SyntaxNode, owner: &str, types: &UnitTypeFacts) -> bool {
    types
        .type_of(&subject.span)
        .is_some_and(|t| t.array_depth == 0 && t.name != owner)
        && ancestors_include(subject, types, &GENERATED)
}

/// `switch (m.getKindCase())` whose case reads a field of another case.
pub fn wrong_oneof() -> TypedHitFind {
    Box::new(|root, types| {
        visits(root, &|kind| kind == "statement")
            .into_iter()
            .map(|visit| visit.node)
            .filter(|node| node.children.iter().any(|c| c.kind == "'switch'"))
            .flat_map(|node| switch_reads(node, types))
            .collect()
    })
}

fn selector_receiver(selector: &str) -> Option<String> {
    let (receiver, member) = selector.strip_suffix("()")?.rsplit_once('.')?;
    let kind = member.strip_prefix("get")?.strip_suffix("Case")?;
    let word = |s: &str| s.chars().all(|c| c.is_ascii_alphanumeric() || c == '_');
    (!receiver.is_empty() && !kind.is_empty() && word(kind)).then(|| receiver.to_owned())
}

fn switch_reads(switch: &SyntaxNode, types: &UnitTypeFacts) -> Vec<Hit> {
    let Some(selector) = all_descendants(switch).into_iter().find(|n| n.kind == EXPRESSION) else {
        return Vec::new();
    };
    let Some(receiver) = selector_receiver(&text(selector)) else {
        return Vec::new();
    };
    let cases: Vec<&str> = types
        .members_of(&selector.span)
        .map(|m| m.fields.iter().map(|f| f.name.as_str()).collect())
        .unwrap_or_default();
    switch
        .children
        .iter()
        .filter(|group| group.kind == "switchBlockStatementGroup")
        .flat_map(|group| reads_in(group, &cases, &receiver))
        .collect()
}

fn reads_in(group: &SyntaxNode, cases: &[&str], receiver: &str) -> Vec<Hit> {
    let labels: Vec<String> = group
        .children
        .iter()
        .filter(|c| c.kind == "switchLabel")
        .map(|label| {
            let written = text(label);
            written.strip_prefix("case").unwrap_or(&written).replace(':', "")
        })
        .collect();
    if labels.iter().any(|l| l == "default") || labels.is_empty() {
        return Vec::new();
    }
    visits(group, &|kind| kind == EXPRESSION)
        .into_iter()
        .filter_map(|visit| {
            let read = oneof_read(&text(visit.node), receiver)?;
            let constant = upper_snake(&read);
            (cases.contains(&constant.as_str()) && !labels.contains(&constant))
                .then(|| Hit::with(visit.node.span, read))
        })
        .collect()
}

fn oneof_read(written: &str, receiver: &str) -> Option<String> {
    let member = written.strip_prefix(receiver)?.strip_prefix('.')?.strip_suffix("()")?;
    let name = member.strip_prefix("get").or_else(|| member.strip_prefix("has"))?;
    (!name.is_empty() && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_'))
        .then(|| name.to_owned())
}

fn upper_snake(camel: &str) -> String {
    let mut out = String::new();
    let mut previous: Option<char> = None;
    for c in camel.chars() {
        if c.is_ascii_uppercase() && previous.is_some_and(|p| p.is_ascii_lowercase() || p.is_ascii_digit()) {
            out.push('_');
        }
        out.push(c.to_ascii_uppercase());
        previous = Some(c);
    }
    out
}
