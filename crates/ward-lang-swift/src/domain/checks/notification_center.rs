//! `swift-notification-center-detachment`: `removeObserver(self)` outside `deinit`. Other types have
//! a `removeObserver` too, so the rule is silent where the file shows that the receiver is one of
//! them: a member of another type, or a name declared with another type.
use super::trees::{child, compact, descendants, leaves, token};
use std::collections::{HashMap, HashSet};
use ward_analysis_api::domain::ir::{SourceUnit, Span, SyntaxNode};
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
        removals_outside_deinit(root, None, &mut removals);
        if removals.is_empty() {
            return Vec::new();
        }
        let mut declared = Declared::default();
        declared_types(root, root.span, None, &mut declared);
        removals
            .into_iter()
            .filter(|(_, receiver, owner)| !is_no_center(&declared, receiver, owner.as_deref()))
            .map(|(call, _, _)| RuleMatch::at(call.span, self.message.clone()))
            .collect()
    }
}

/// A removal with its receiver and the name of the type it is in.
type Removal<'a> = (&'a SyntaxNode, &'a SyntaxNode, Option<String>);

/// Each `receiver.removeObserver(self…)` below `node` that is not in a `deinit`.
fn removals_outside_deinit<'a>(node: &'a SyntaxNode, owner: Option<&str>, found: &mut Vec<Removal<'a>>) {
    if node.kind == "deinitializer_declaration" {
        return;
    }
    if let Some(receiver) = removal_of_self(node) {
        found.push((node, receiver, owner.map(str::to_owned)));
    }
    let named = type_name(node);
    let owner = named.as_deref().or(owner);
    node.children.iter().for_each(|child| removals_outside_deinit(child, owner, found));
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

/// Where a declaration of a name can be used.
enum Scope {
    /// A property of the type of that name, in any of its bodies.
    Member(String),
    /// A block, a function or the file.
    Within(Span),
}

/// What the file declares about names and types.
#[derive(Default)]
struct Declared {
    /// Each declaration of a name, with its type where an annotation or a constructor call says it.
    names: HashMap<String, Vec<(Scope, Option<String>)>>,
    /// The classes with a supertype that is a notification center.
    centers: HashSet<String>,
}

impl Declared {
    /// Whether the declarations that `name` means at `at` all give a type that is no center.
    fn is_no_center(&self, name: &str, at: Span, member_of: Option<&str>, of_self: bool) -> bool {
        let Some(all) = self.names.get(name) else { return false };
        let size = |scope: &Scope| match scope {
            Scope::Within(span) if !of_self && span.start_offset() <= at.start_offset() && at.end_offset() <= span.end_offset() => {
                Some(span.end_offset() - span.start_offset())
            }
            _ => None,
        };
        let innermost = all.iter().filter_map(|(scope, _)| size(scope)).min();
        let meant: Vec<&Option<String>> = all
            .iter()
            .filter(|(scope, _)| match (innermost, scope) {
                (Some(smallest), _) => size(scope) == Some(smallest),
                (None, Scope::Member(owner)) => member_of == Some(owner),
                (None, Scope::Within(_)) => false,
            })
            .map(|(_, type_)| type_)
            .collect();
        !meant.is_empty()
            && meant.iter().all(|type_| type_.as_ref().is_some_and(|type_| !type_.ends_with("Center") && !self.centers.contains(type_)))
    }
}

fn is_no_center(declared: &Declared, receiver: &SyntaxNode, owner: Option<&str>) -> bool {
    let tokens: Vec<&str> = leaves(receiver).into_iter().filter_map(token).collect();
    if tokens.iter().any(|part| part.contains(CENTER)) {
        return false;
    }
    match tokens.as_slice() {
        [name] => declared.is_no_center(name, receiver.span, owner, false),
        ["self", ".", name] => declared.is_no_center(name, receiver.span, owner, true),
        // `PHPhotoLibrary.shared()`: the shared object of a type, which is not named like a center
        [first, ".", "shared"] | [first, ".", "shared", "(", ")"] => {
            first.starts_with(char::is_uppercase) && !first.ends_with("Center") && !declared.centers.contains(*first)
        }
        _ => false,
    }
}

/// The name of the type that `node` declares or extends.
fn type_name(node: &SyntaxNode) -> Option<String> {
    let kind = node.kind.as_str();
    if !matches!(kind, "class_declaration" | "struct_declaration" | "actor_declaration" | "enum_declaration" | "extension_declaration") {
        return None;
    }
    node.children
        .iter()
        .find(|part| part.kind.ends_with("_name") || part.kind == "type_identifier")
        .map(compact)
}

/// The declarations below `node`, which is in `scope`.
fn declared_types(node: &SyntaxNode, scope: Span, owner: Option<&str>, found: &mut Declared) {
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
        "optional_binding_condition" => child(node, "pattern").map(|pattern| (compact(pattern), annotated(pattern))),
        _ => None,
    };
    if let Some((name, type_)) = declared {
        let place = owner.map_or_else(|| Scope::Within(scope), |owner| Scope::Member(owner.to_owned()));
        found.names.entry(name).or_default().push((place, type_));
    }
    let named = type_name(node);
    let opens = matches!(node.kind.as_str(), "code_block" | "function_declaration" | "initializer_declaration" | "closure_expression" | "if_statement");
    let scope = if opens { node.span } else { scope };
    // a declaration below a function or a block is local, not a member
    let owner = named.as_deref().or_else(|| owner.filter(|_| !opens));
    node.children.iter().for_each(|child| declared_types(child, scope, owner, found));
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
