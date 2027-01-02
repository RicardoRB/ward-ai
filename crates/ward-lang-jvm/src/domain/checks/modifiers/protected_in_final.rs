//! Protected members of final classes.
use crate::domain::checks::node_readers::modifier_words;
use crate::domain::checks::library_names::LocalClasses;
use crate::domain::checks::jsyntax::{
    method_of, name_of,
};
use crate::domain::checks::members;
use crate::domain::checks::finder_checks::{Find, Hit, all_descendants};
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::{text, visits};

/// What a protected member of a final class is known to be.
enum Protection {
    /// It overrides, so its access cannot be reduced.
    Required,
    /// The file shows no method it must stay protected for: private or package access would do.
    /// `overridden` says whether the file declares the method it overrides.
    Free { overridden: bool },
    /// A method that may override one of a superclass the file does not declare.
    Unproven,
}

fn parameter_types(method: &SyntaxNode) -> Vec<String> {
    all_descendants(method)
        .into_iter()
        .filter(|n| n.kind == "formalParameters")
        .take(1)
        .flat_map(all_descendants)
        .filter(|n| n.kind == "formalParameter")
        .filter_map(|p| p.children.iter().find(|c| c.kind == "typeType").map(text))
        .collect()
}

fn type_variables(node: &SyntaxNode) -> Vec<String> {
    node.children
        .iter()
        .filter(|c| c.kind == "typeParameters")
        .flat_map(|list| &list.children)
        .filter(|c| c.kind == "typeParameter")
        .map(name_of)
        .collect()
}

/// The method a member declares, generic or not.
fn declared_method(member: &SyntaxNode) -> Option<&SyntaxNode> {
    method_of(member).or_else(|| all_descendants(member).into_iter().take_while(|n| n.kind != "classBody").find(|n| n.kind == "methodDeclaration"))
}

/// The modifiers of the method of `class` that `method` overrides, if `class` declares one.
fn overridden(class: &SyntaxNode, method: &SyntaxNode) -> Option<Vec<String>> {
    let wanted = parameter_types(method);
    let members = members::body(class).map(members::members).unwrap_or_default();
    members.into_iter().map(|member| (modifier_words(member), declared_method(member))).find_map(|(words, candidate)| {
        let candidate = candidate.filter(|_| !words.iter().any(|m| m == "private" || m == "static"))?;
        let found = parameter_types(candidate);
        let open = [type_variables(class), type_variables(candidate)].concat();
        let same = name_of(candidate) == name_of(method)
            && found.len() == wanted.len()
            && found.iter().zip(&wanted).all(|(there, here)| there == here || open.contains(there));
        same.then_some(words)
    })
}

/// The superclass the declaration extends, as written, other than `Object`.
fn extended(class: &SyntaxNode) -> Option<String> {
    let at = class.children.iter().position(|c| c.kind == "'extends'")?;
    let written = text(class.children.get(at + 1)?);
    let written = written.split('<').next().unwrap_or(&written);
    (!matches!(written, "Object" | "java.lang.Object")).then(|| written.to_owned())
}

/// What the protected method `method` of the class overrides, looking at the classes of the file.
fn protection<'a>(classes: &LocalClasses<'a>, ancestors: &[&'a SyntaxNode], class: &'a SyntaxNode, method: &SyntaxNode) -> Protection {
    // `Object` declares these two protected.
    if matches!(name_of(method).as_str(), "clone" | "finalize") && parameter_types(method).is_empty() {
        return Protection::Required;
    }
    let mut current = class;
    let mut seen = Vec::new();
    loop {
        let Some(name) = extended(current) else { return Protection::Free { overridden: false } };
        let Some(parent) = classes.resolve(ancestors, &name) else { return Protection::Unproven };
        // A cycle of `extends` does not compile.
        if seen.iter().any(|class| std::ptr::eq(*class, parent)) {
            return Protection::Free { overridden: false };
        }
        seen.push(parent);
        if let Some(words) = overridden(parent, method) {
            // An override of a package method may stay at package access.
            let needed = words.iter().any(|m| m == "protected" || m == "public");
            return if needed { Protection::Required } else { Protection::Free { overridden: true } };
        }
        current = parent;
    }
}

/// A protected member of a final class, unless it overrides. An `@Override` method is reported only
/// when the file declares the method it overrides with less than protected access; another method
/// that may override one of a superclass from another file is reported with low certainty.
pub const PROTECTED_IN_FINAL: Find = |root, _| {
    let classes = LocalClasses::of(root);
    let mut hits = Vec::new();
    for visit in visits(root, &|k| k == "classDeclaration") {
        let wrapper = visit
            .ancestors
            .iter()
            .rev()
            .find(|a| a.kind == "classBodyDeclaration" || a.kind == "typeDeclaration");
        if !wrapper.is_some_and(|w| modifier_words(w).iter().any(|m| m == "final")) {
            continue;
        }
        let members = members::body(visit.node)
            .map(members::members)
            .unwrap_or_default();
        for member in members {
            let words = modifier_words(member);
            if !words.iter().any(|m| m == "protected") {
                continue;
            }
            let found = declared_method(member).map_or(Protection::Free { overridden: false }, |method| protection(&classes, &visit.ancestors, visit.node, method));
            let annotated = words.iter().any(|m| m == "@Override" || m == "@java.lang.Override");
            match found {
                Protection::Free { overridden } if overridden || !annotated => hits.push(Hit::at(member.span)),
                Protection::Unproven if !annotated => hits.push(Hit { low: true, ..Hit::at(member.span) }),
                // An override keeps at least the access of the method it overrides.
                Protection::Required | Protection::Free { .. } | Protection::Unproven => {}
            }
        }
    }
    hits
};
