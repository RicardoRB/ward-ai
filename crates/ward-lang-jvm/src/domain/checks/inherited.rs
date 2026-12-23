//! Checks that compare what a class declares with what it inherits.
use super::field_accesses::{FieldAccesses, Use};
use super::initialization::simple_name;
use super::jnodes::{kid, type_text};
use super::members;
use super::support::{TypedFind, all_descendants};
use std::collections::{BTreeMap, BTreeSet};
use ward_analysis_api::domain::ir::{Span, SyntaxNode};
use ward_analysis_api::domain::types::{CallTarget, FactKind, TypeMembers, TypeRef};
use ward_analysis_engine::domain::check::{text, visits};
use ward_analysis_engine::domain::rule::FactNeed;

const CLASS: &str = "classDeclaration";
const ADAPTER: &str = "Adapter";
const DEPRECATED: &str = "@Deprecated";
const JAVA_DEPRECATED: &str = "java.lang.Deprecated";

/// What the inherited-member check looks for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    /// A field with the name of an inherited field.
    FieldMasks,
    /// A static method with the signature of an inherited static method.
    StaticHiding,
    /// A method whose name differs from another visible method only in case.
    CaseConfusion,
    /// Like `CaseConfusion`, but one of the two methods is deprecated.
    CaseConfusionIntentional,
    /// A method of an `*Adapter` subclass that overloads an adapter method.
    AdapterOverload,
}

impl Mode {
    /// The mode a rule names.
    pub fn named(name: &str) -> Option<Self> {
        match name {
            "field-masks" => Some(Self::FieldMasks),
            "static-hiding" => Some(Self::StaticHiding),
            "case-confusion" => Some(Self::CaseConfusion),
            "case-confusion-intentional" => Some(Self::CaseConfusionIntentional),
            "adapter-overload" => Some(Self::AdapterOverload),
            _ => None,
        }
    }
}

/// What the inherited-member check reads.
pub fn need() -> FactNeed {
    FactNeed::of(&[CLASS], &[FactKind::Members])
}

struct Method<'a> {
    name: String,
    node: &'a SyntaxNode,
    is_static: bool,
    parameter_types: Vec<String>,
}

fn methods_of(class: &SyntaxNode) -> Vec<Method<'_>> {
    let Some(body) = members::body(class) else {
        return Vec::new();
    };
    members::members(body)
        .into_iter()
        .filter_map(|member| {
            let node = member
                .children
                .iter()
                .filter(|c| c.kind == "memberDeclaration")
                .flat_map(|c| c.children.iter())
                .find(|c| c.kind == members::METHOD)?;
            Some(Method {
                name: kid(node, "identifier").map(text).unwrap_or_default(),
                node,
                is_static: member
                    .children
                    .iter()
                    .any(|c| c.kind == "modifier" && text(c) == "static"),
                parameter_types: parameter_types(node),
            })
        })
        .collect()
}

fn parameter_types(method: &SyntaxNode) -> Vec<String> {
    all_descendants(method)
        .into_iter()
        .filter(|n| n.kind == "formalParameter")
        .map(|p| {
            kid(p, "typeType")
                .map(|t| simple_name(&type_text(t)))
                .unwrap_or_default()
        })
        .collect()
}

fn simple(ty: &TypeRef) -> String {
    let name = ty.name.rsplit('.').next().unwrap_or(&ty.name);
    format!("{name}{}", "[]".repeat(ty.array_depth))
}

fn same_signature(method: &Method<'_>, inherited: &CallTarget) -> bool {
    inherited
        .parameters
        .iter()
        .map(simple)
        .eq(method.parameter_types.iter().cloned())
}

fn field_masks(class: &SyntaxNode, inherited: &TypeMembers) -> Vec<Span> {
    let names: BTreeSet<&str> = inherited
        .inherited_fields
        .iter()
        .map(|f| f.name.as_str())
        .collect();
    FieldAccesses::of(class)
        .fields
        .iter()
        .filter(|f| names.contains(f.name.as_str()))
        .map(|f| f.declarator.span)
        .collect()
}

fn static_hiding(class: &SyntaxNode, inherited: &TypeMembers) -> Vec<Span> {
    methods_of(class)
        .into_iter()
        .filter(|m| {
            m.is_static
                && inherited
                    .inherited_methods
                    .iter()
                    .any(|i| i.is_static && i.name == m.name && same_signature(m, i))
        })
        .map(|m| m.node.span)
        .collect()
}

fn adapter_overload(class: &SyntaxNode, inherited: &TypeMembers) -> Vec<Span> {
    if !inherited
        .ancestors
        .iter()
        .any(|a| a.name.ends_with(ADAPTER))
    {
        return Vec::new();
    }
    methods_of(class)
        .into_iter()
        .filter(|m| {
            let same_name: Vec<&CallTarget> = inherited
                .inherited_methods
                .iter()
                .filter(|i| i.name == m.name)
                .collect();
            !same_name.is_empty() && !same_name.iter().any(|i| same_signature(m, i))
        })
        .map(|m| m.node.span)
        .collect()
}

fn deprecated_names(class: &SyntaxNode) -> BTreeSet<String> {
    let Some(body) = members::body(class) else {
        return BTreeSet::new();
    };
    let mut names = BTreeSet::new();
    for member in members::members(body) {
        let Some(declaration) = members::declaration(member) else {
            continue;
        };
        if declaration.kind != members::METHOD && declaration.kind != members::CONSTRUCTOR {
            continue;
        }
        let marked = member
            .children
            .iter()
            .filter(|c| c.span != declaration.span)
            .any(|c| text(c).contains(DEPRECATED));
        if marked {
            names.insert(kid(declaration, "identifier").map(text).unwrap_or_default());
        }
    }
    names
}

fn case_confusion(class: &SyntaxNode, inherited: &TypeMembers, intentional: bool) -> Vec<Span> {
    let mut visible: Vec<(String, bool)> = inherited
        .inherited_methods
        .iter()
        .map(|m| {
            (
                m.name.clone(),
                m.annotations.iter().any(|a| a == JAVA_DEPRECATED),
            )
        })
        .collect();
    let deprecated = deprecated_names(class);
    let mut found = Vec::new();
    for method in methods_of(class) {
        let own = deprecated.contains(&method.name);
        let confusing = visible.iter().any(|(name, flagged)| {
            name.eq_ignore_ascii_case(&method.name)
                && *name != method.name
                && intentional == (own || *flagged)
        });
        if confusing {
            found.push(method.node.span);
        }
        visible.push((method.name, own));
    }
    found
}

/// The members a class declares against what it inherits, by mode.
pub fn inherited_member(mode: Mode) -> TypedFind {
    Box::new(move |root, types| {
        let unknown = TypeMembers::default();
        let mut spans = Vec::new();
        for visit in visits(root, &|k| k == CLASS) {
            let inherited = types.members_of(&visit.node.span).unwrap_or(&unknown);
            spans.extend(match mode {
                Mode::FieldMasks => field_masks(visit.node, inherited),
                Mode::StaticHiding => static_hiding(visit.node, inherited),
                Mode::CaseConfusion => case_confusion(visit.node, inherited, false),
                Mode::CaseConfusionIntentional => case_confusion(visit.node, inherited, true),
                Mode::AdapterOverload => adapter_overload(visit.node, inherited),
            });
        }
        spans
    })
}

fn members_returning(class: &SyntaxNode, name: &str) -> BTreeSet<String> {
    let mut names: BTreeSet<String> = methods_of(class)
        .into_iter()
        .filter(|m| {
            m.node
                .children
                .iter()
                .find(|c| c.kind == "typeType" || c.kind == "typeTypeOrVoid")
                .is_some_and(|t| text(t) == name)
        })
        .filter(|m| !returns_only_this(m.node))
        .map(|m| m.name)
        .collect();
    for member in FieldAccesses::of(class)
        .members
        .iter()
        .filter(|m| m.accesses.iter().any(|a| a.usage != Use::Read))
    {
        names.remove(&member.name);
    }
    names
}

/// Whether every `return` of the method gives `this`, as a fluent method that changes the object
/// does: dropping its result loses no value.
fn returns_only_this(method: &SyntaxNode) -> bool {
    let returns: Vec<String> = visits(method, &|k| k == "statement")
        .into_iter()
        .map(|v| text(v.node))
        .filter(|written| written.starts_with("return"))
        .collect();
    !returns.is_empty() && returns.iter().all(|written| written == "returnthis;")
}

/// The names of the methods, per class, that return the class and write none of its fields.
fn pure_methods(root: &SyntaxNode) -> BTreeMap<String, BTreeSet<String>> {
    let mut pure = BTreeMap::new();
    for visit in visits(root, &|k| k == CLASS) {
        let name = kid(visit.node, "identifier").map(text).unwrap_or_default();
        let methods = members_returning(visit.node, &name);
        pure.entry(name).or_insert(methods);
    }
    pure
}

/// What the inferred-ignored-result check reads.
pub fn ignored_need() -> FactNeed {
    FactNeed::of(&["expression"], &[FactKind::Call])
}

/// A statement that drops the result of a method of this file that looks pure.
pub fn inferred_ignored_result() -> TypedFind {
    Box::new(|root, types| {
        let pure = pure_methods(root);
        visits(root, &|k| k == "statement")
            .into_iter()
            .map(|v| v.node)
            .filter(|statement| {
                let [first, _] = statement.children.as_slice() else {
                    return false;
                };
                first.kind == "expression"
                    && types
                        .call_target(&first.span)
                        .is_some_and(|call| returns_declaring(call, &pure))
            })
            .map(|statement| statement.span)
            .collect()
    })
}

fn returns_declaring(call: &CallTarget, pure: &BTreeMap<String, BTreeSet<String>>) -> bool {
    let Some(owner) = call
        .declaring_type
        .as_ref()
        .map(|t| t.name.rsplit('.').next().unwrap_or(&t.name).to_owned())
    else {
        return false;
    };
    call.return_type
        .as_ref()
        .is_some_and(|r| r.name.rsplit('.').next().unwrap_or(&r.name) == owner)
        && pure
        .get(&owner)
        .is_some_and(|names| names.contains(&call.name))
}
