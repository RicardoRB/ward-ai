//! `swift-notification-center-detachment`: `removeObserver(self)` outside `deinit`. Other types have
//! a `removeObserver` too, so the rule is silent where the file shows that the receiver is one of
//! them: a member of another type, or a name declared with another type.
use super::trees::{child, compact, descendants, leaves, token};
use std::collections::{HashMap, HashSet};
use ward_analysis_api::domain::ir::{SourceUnit, SyntaxNode};
use ward_analysis_engine::domain::check::RuleCheck;
use ward_analysis_engine::domain::rule::RuleMatch;

const CENTER: &str = "otificationCenter";

/// The check of the rule.
pub struct NotificationCenterDetachment {
    /// The rule's message.
    pub message: String,
}

impl RuleCheck for NotificationCenterDetachment {
    fn matches(&self, root: &SyntaxNode, _unit: &SourceUnit) -> Vec<RuleMatch> {
        let mut removals = Vec::new();
        removals_outside_deinit(root, &mut removals);
        if removals.is_empty() {
            return Vec::new();
        }
        let mut declared = Declared::default();
        declared_types(root, &mut declared);
        removals
            .into_iter()
            .filter(|(_, receiver)| !is_no_center(&declared, receiver))
            .map(|(call, _)| RuleMatch::at(call.span, self.message.clone()))
            .collect()
    }
}

/// Each `receiver.removeObserver(self…)` below `node` that is not in a `deinit`, with its receiver.
fn removals_outside_deinit<'a>(node: &'a SyntaxNode, found: &mut Vec<(&'a SyntaxNode, &'a SyntaxNode)>) {
    if node.kind == "deinitializer_declaration" {
        return;
    }
    if let Some(receiver) = removal_of_self(node) {
        found.push((node, receiver));
    }
    node.children.iter().for_each(|child| removals_outside_deinit(child, found));
}

/// The receiver of `removeObserver(self)` or `removeObserver(self, name: …)`.
fn removal_of_self(node: &SyntaxNode) -> Option<&SyntaxNode> {
    let [callee, clause] = node.children.as_slice() else { return None };
    if node.kind != "postfix_expression" || clause.kind != "function_call_argument_clause" {
        return None;
    }
    let tokens: Vec<&str> = leaves(clause).into_iter().filter_map(token).collect();
    let of_self = matches!(tokens.as_slice(), ["(", "self", ")"] | ["(", "self", ",", "name", ":", ..]);
    match callee.children.as_slice() {
        [receiver, dot, name] if of_self && token(dot) == Some(".") && compact(name) == "removeObserver" => Some(receiver),
        _ => None,
    }
}

/// What the file declares about names and types.
#[derive(Default)]
struct Declared {
    /// The type of each declaration of a name, none where neither an annotation nor a constructor
    /// call says it.
    names: HashMap<String, Vec<Option<String>>>,
    /// The classes with a supertype that is a notification center.
    centers: HashSet<String>,
}

fn is_no_center(declared: &Declared, receiver: &SyntaxNode) -> bool {
    let tokens: Vec<&str> = leaves(receiver).into_iter().filter_map(token).collect();
    if tokens.iter().any(|part| part.contains(CENTER)) {
        return false;
    }
    match tokens.as_slice() {
        // every declaration of the name gives a type, and none is named like a center
        [name] | ["self", ".", name] => declared.names.get(*name).is_some_and(|types| {
            types.iter().all(|type_| type_.as_ref().is_some_and(|type_| !type_.ends_with("Center") && !declared.centers.contains(type_)))
        }),
        // `PHPhotoLibrary.shared()`: a member of a type, which is not named like a center
        [first, ".", ..] => first.starts_with(char::is_uppercase) && *first != "Self",
        _ => false,
    }
}

/// The declarations below `node`.
fn declared_types(node: &SyntaxNode, found: &mut Declared) {
    let inherits_center = || child(node, "type_inheritance_clause").is_some_and(|clause| compact(clause).contains(CENTER));
    if node.kind == "class_declaration" && inherits_center() {
        found.centers.extend(child(node, "class_name").map(compact));
    }
    let annotated = |node: &SyntaxNode| child(node, "type_annotation").and_then(|annotation| child(annotation, "type_")).map(compact);
    let declared = match node.kind.as_str() {
        "pattern_initializer" => child(node, "pattern").and_then(|pattern| {
            let name = child(pattern, "identifier_pattern").map(compact)?;
            Some((name, annotated(pattern).or_else(|| constructed(node))))
        }),
        "variable_declaration" => child(node, "variable_name").map(|name| (compact(name), annotated(node))),
        "parameter" => child(node, "local_parameter_name").map(|name| (compact(name), annotated(node))),
        _ => None,
    };
    if let Some((name, type_)) = declared {
        found.names.entry(name).or_default().push(type_);
    }
    node.children.iter().for_each(|child| declared_types(child, found));
}

/// `Registry` of `= Registry(…)`.
fn constructed(initializer: &SyntaxNode) -> Option<String> {
    let value = child(initializer, "initializer")?;
    let call = descendants(value, "function_call_argument_clause").first().copied()?;
    let tokens: Vec<&str> = leaves(value).into_iter().filter_map(token).collect();
    match tokens.as_slice() {
        ["=", type_, "(", ..] if type_.starts_with(char::is_uppercase) && leaves(call).len() + 2 == tokens.len() => Some((*type_).to_owned()),
        _ => None,
    }
}
