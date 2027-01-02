//! Class-level checks of how a class is shaped for its callers: a bean without accessors or a
//! no-argument constructor, and a public method that passes an overridable parameter value into
//! `doPrivileged` and also uses it outside.
use crate::domain::checks::classes::unchanging_value::unchanging;
use crate::domain::checks::metrics::class_metrics::parameter_count;
use crate::domain::checks::jnodes::{Member, holder_modifiers, kid, members_of, modifiers, name};
use crate::domain::checks::members::{CONSTRUCTOR, FIELD, METHOD};
use crate::domain::checks::finder_checks::{FindBoxed, Hit, TypedHitFind, all_descendants};
use std::collections::BTreeSet;
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_api::domain::types::{FactKind, UnitTypeFacts};
use ward_analysis_engine::domain::check::{text, visits};
use ward_analysis_engine::domain::rule::FactNeed;

fn declared_type(declaration: &SyntaxNode) -> Option<String> {
    declaration
        .children
        .iter()
        .find(|c| matches!(c.kind.as_str(), "typeType" | "typeTypeOrVoid"))
        .map(text)
}

fn package_of(unit: &SyntaxNode) -> String {
    let written = kid(unit, "packageDeclaration").map(text).unwrap_or_default();
    let body = written.strip_prefix("package").unwrap_or(&written);
    body.strip_suffix(';').unwrap_or(body).to_owned()
}

/// A class of the listed packages that is not a bean: no no-argument constructor, or a field
/// without a getter and a setter of its type.
pub fn invalid_java_bean(packages: BTreeSet<String>) -> FindBoxed {
    Box::new(move |root, _| {
        if packages.is_empty() {
            return Vec::new();
        }
        let own = package_of(root);
        if !packages.iter().any(|p| own == *p || own.starts_with(&format!("{p}."))) {
            return Vec::new();
        }
        visits(root, &|kind| kind == "classDeclaration")
            .into_iter()
            .flat_map(|visit| bean_reports(visit.node))
            .collect()
    })
}

fn bean_reports(class: &SyntaxNode) -> Vec<Hit> {
    let members = members_of(class);
    let methods: Vec<&SyntaxNode> = members
        .iter()
        .map(|m| m.node)
        .filter(|n| n.kind == METHOD)
        .collect();
    let mut reports = Vec::new();
    if !has_no_argument_constructor(&members) {
        reports.push(Hit::with(class.span, format!("{} constructor", name(class))));
    }
    for member in members.iter().filter(|m| is_bean_field(m)) {
        reports.extend(field_reports(member, &methods));
    }
    reports
}

fn has_no_argument_constructor(members: &[Member<'_>]) -> bool {
    let constructors: Vec<&SyntaxNode> = members
        .iter()
        .map(|m| m.node)
        .filter(|n| n.kind == CONSTRUCTOR)
        .collect();
    constructors.is_empty() || constructors.iter().any(|c| parameter_count(c) == 0)
}

fn is_bean_field(member: &Member<'_>) -> bool {
    let modifiers = holder_modifiers(member.holder);
    member.node.kind == FIELD
        && !modifiers.iter().any(|m| m == "static" || m == "transient")
}

fn field_reports(member: &Member<'_>, methods: &[&SyntaxNode]) -> Vec<Hit> {
    let Some(ty) = declared_type(member.node) else {
        return Vec::new();
    };
    crate::domain::checks::jnodes::field_names(member.node)
        .into_iter()
        .filter(|field| !accessors_complete(field, &ty, methods))
        .map(|field| Hit::with(member.holder.span, field))
        .collect()
}

fn capitalized(field: &str) -> String {
    let mut chars = field.chars();
    chars
        .next()
        .map(|first| first.to_uppercase().chain(chars).collect())
        .unwrap_or_default()
}

fn accessors_complete(field: &str, ty: &str, methods: &[&SyntaxNode]) -> bool {
    let cap = capitalized(field);
    let getter = methods.iter().any(|m| {
        let method = name(m);
        (method == format!("get{cap}") || (ty == "boolean" && method == format!("is{cap}")))
            && parameter_count(m) == 0
            && declared_type(m).as_deref() == Some(ty)
    });
    let setter = methods.iter().any(|m| {
        name(m) == format!("set{cap}")
            && parameter_count(m) == 1
            && all_descendants(m)
                .into_iter()
                .find(|n| n.kind == "formalParameter")
                .and_then(declared_type)
                .as_deref()
                == Some(ty)
    });
    getter && setter
}

/// What `privileged-parameter-call` reads.
#[must_use]
pub fn privileged_need() -> FactNeed {
    FactNeed::of(&["expression"], &[FactKind::Call, FactKind::Type, FactKind::Shape])
}

struct Use<'a> {
    parameter: String,
    name: String,
    declaring: String,
    node: &'a SyntaxNode,
}

impl Use<'_> {
    fn same_call(&self, other: &Use<'_>) -> bool {
        self.parameter == other.parameter
            && self.name == other.name
            && self.declaring == other.declaring
    }
}

fn parameters(method: &SyntaxNode) -> BTreeSet<String> {
    kid(method, "formalParameters")
        .map(|list| {
            all_descendants(list)
                .into_iter()
                .filter(|n| n.kind == "variableDeclaratorId")
                .map(text)
                .collect()
        })
        .unwrap_or_default()
}

fn uses_in<'a>(
    root: &SyntaxNode,
    scope: &'a SyntaxNode,
    parameters: &BTreeSet<String>,
    types: &UnitTypeFacts,
) -> Vec<Use<'a>> {
    all_descendants(scope)
        .into_iter()
        .filter_map(|node| {
            let [receiver, _, call] = node.children.as_slice() else {
                return None;
            };
            if node.kind != "expression" || call.kind != "methodCall" {
                return None;
            }
            let parameter = text(receiver);
            let target = types.call_target(&node.span)?;
            let overridable = !target.is_static
                && target.is_final == Some(false)
                && target.return_type.as_ref().is_some_and(|r| r.name != "void");
            (parameters.contains(&parameter) && overridable && !unchanging(root, receiver, &target.name, types)).then(|| Use {
                parameter,
                name: target.name.clone(),
                declaring: target.declaring_type.as_ref().map(|t| t.name.clone()).unwrap_or_default(),
                node,
            })
        })
        .collect()
}

/// A parameter value used both inside and outside a `doPrivileged` action of a public method.
pub fn privileged_parameter_call() -> TypedHitFind {
    Box::new(|root, types| {
        let mut found = Vec::new();
        for visit in visits(root, &|kind| kind == "classDeclaration") {
            if !modifiers(&visit).iter().any(|m| m == "public") {
                continue;
            }
            for member in members_of(visit.node) {
                let mods = holder_modifiers(member.holder);
                let public_instance = mods.iter().any(|m| m == "public") && !mods.iter().any(|m| m == "static");
                if member.node.kind == METHOD && public_instance {
                    found.extend(privileged_reports(root, member.node, types));
                }
            }
        }
        found
    })
}

fn privileged_reports(root: &SyntaxNode, method: &SyntaxNode, types: &UnitTypeFacts) -> Vec<Hit> {
    let names = parameters(method);
    let actions: Vec<&SyntaxNode> = all_descendants(method)
        .into_iter()
        .filter(|n| n.kind == "methodCall" && kid(n, "identifier").map(text).as_deref() == Some("doPrivileged"))
        .collect();
    let inside: Vec<Use<'_>> = actions
        .iter()
        .flat_map(|action| uses_in(root, action, &names, types))
        .collect();
    uses_in(root, method, &names, types)
        .into_iter()
        .filter(|used| !actions.iter().any(|action| contains(action, used.node)))
        .filter(|used| inside.iter().any(|other| used.same_call(other)))
        .map(|used| Hit::with(used.node.span, used.name))
        .collect()
}

fn contains(outer: &SyntaxNode, inner: &SyntaxNode) -> bool {
    outer.span.start_offset() <= inner.span.start_offset()
        && inner.span.start_offset() < outer.span.end_offset()
}
