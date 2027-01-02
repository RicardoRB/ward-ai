//! `AutoValue_` constructor arguments out of order.
use ward_analysis_engine::domain::regex::Builtin;
use crate::domain::checks::jnodes::{imported, kid, kids, members_of, modifiers, name, resolves};
use crate::domain::checks::members;
use crate::domain::checks::finder_checks::{FindBoxed, Hit, all_descendants};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::LazyLock;
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::{text, visits};

fn regex(source: &str) -> Builtin {
    Builtin::new(source)
}

// ---- auto-value-order ----

fn is_auto_value(annotation: &str, imports: &BTreeSet<String>) -> bool {
    annotation == "@com.google.auto.value.AutoValue"
        || (annotation == "@AutoValue"
            && resolves(imports, "AutoValue", "com.google.auto.value.AutoValue"))
}

fn has_clause(class: &SyntaxNode, keyword: &str) -> bool {
    class.children.iter().any(|c| c.kind == keyword)
}

fn accessor(member: &crate::domain::checks::jnodes::Member<'_>) -> bool {
    let mods = crate::domain::checks::jnodes::holder_modifiers(member.holder);
    let method = member.node;
    method.kind == members::METHOD
        && mods.iter().any(|m| m == "abstract")
        && !mods.iter().any(|m| m == "static")
        && kid(method, "formalParameters").is_none_or(|l| {
            !all_descendants(l)
                .into_iter()
                .any(|n| n.kind == "formalParameter" || n.kind == "receiverParameter")
        })
        && !["toString", "hashCode"].contains(&name(method).as_str())
        && method
            .children
            .iter()
            .find(|c| c.kind == "typeType" || c.kind == "typeTypeOrVoid")
            .is_some_and(|t| text(t) != "void")
}

fn property(accessor: &str, getter: &Builtin) -> String {
    let Some(found) = getter.captures(accessor) else {
        return accessor.to_owned();
    };
    let stem = found.text(2);
    let mut chars = stem.chars();
    let (Some(first), Some(second)) = (chars.next(), chars.next()) else {
        return stem.to_lowercase();
    };
    if second.is_uppercase() {
        stem.to_owned()
    } else {
        format!("{}{}{}", first.to_lowercase(), second, chars.as_str())
    }
}

/// The name of a getter, split after its prefix.
static GETTER: LazyLock<Builtin> = LazyLock::new(|| regex("^(get|is)([A-Z].*)$"));

fn property_names(class: &SyntaxNode) -> Vec<String> {
    let accessors: Vec<String> = members_of(class)
        .iter()
        .filter(|m| accessor(m))
        .map(|m| name(m.node))
        .collect();
    let prefixed = accessors.iter().all(|n| GETTER.is_whole_match(n));
    accessors
        .into_iter()
        .map(|n| if prefixed { property(&n, &GETTER) } else { n })
        .collect()
}

fn auto_value_properties(root: &SyntaxNode) -> BTreeMap<String, Vec<String>> {
    let imports = imported(root);
    visits(root, &|k| k == "classDeclaration")
        .into_iter()
        .filter(|visit| modifiers(visit).iter().any(|m| is_auto_value(m, &imports)))
        .filter(|visit| {
            !has_clause(visit.node, "'extends'") && !has_clause(visit.node, "'implements'")
        })
        .map(|visit| (name(visit.node), property_names(visit.node)))
        .collect()
}

/// A plain or `this.`-qualified name.
static OWN_NAME: LazyLock<Builtin> = LazyLock::new(|| regex("^(?:this\\.)?([A-Za-z_$][\\w$]*)$"));

fn argument_names(creator: &SyntaxNode) -> Vec<String> {
    let arguments = kid(creator, "classCreatorRest")
        .and_then(|rest| kid(rest, "arguments"))
        .and_then(|list| kid(list, "expressionList"))
        .map(|list| kids(list, "expression"))
        .unwrap_or_default();
    let mut names = Vec::new();
    for argument in arguments {
        let Some(found) = OWN_NAME.captures(&text(argument)) else {
            return Vec::new();
        };
        names.push(found.text(1).to_owned());
    }
    names
}

/// An `AutoValue_` constructor call whose arguments are a permutation of the properties.
pub fn auto_value_order() -> FindBoxed {
    Box::new(|root, _| {
        let properties = auto_value_properties(root);
        if properties.is_empty() {
            return Vec::new();
        }
        visits(root, &|k| k == "creator")
            .into_iter()
            .filter_map(|visit| {
                let created = kid(visit.node, "createdName").map(text).unwrap_or_default();
                let up = visit.ancestors.last()?;
                if !created.starts_with("AutoValue_") {
                    return None;
                }
                let expected = properties.get(created.rsplit('_').next().unwrap_or(""))?;
                let given = argument_names(visit.node);
                let same: BTreeSet<&String> = given.iter().collect();
                let wanted: BTreeSet<&String> = expected.iter().collect();
                let permuted =
                    given.len() == expected.len() && same == wanted && same.len() == given.len();
                (permuted && &given != expected).then(|| Hit::at(up.span))
            })
            .collect()
    })
}
