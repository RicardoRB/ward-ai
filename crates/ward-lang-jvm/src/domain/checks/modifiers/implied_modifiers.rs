//! The checks that ask for the modifiers the language implies, and the record accessor override.
use crate::domain::checks::finder_checks::{FindBoxed, Hit, all_descendants};
use std::collections::BTreeSet;
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::{text, visits};

const CLASS_BODY: &str = "classBodyDeclaration";
const INTERFACE_BODY: &str = "interfaceBodyDeclaration";
const MEMBER: &str = "interfaceMemberDeclaration";
const CLASS_MODIFIERS: [&str; 2] = ["modifier", "classOrInterfaceModifier"];
const INTERFACE_MODIFIERS: [&str; 3] = ["modifier", "classOrInterfaceModifier", "interfaceMethodModifier"];
const METHOD_KINDS: [&str; 2] = ["interfaceMethodDeclaration", "genericInterfaceMethodDeclaration"];
const NESTED_TYPES: [&str; 4] = [
    "classDeclaration",
    "interfaceDeclaration",
    "enumDeclaration",
    "recordDeclaration",
];
const NOT_ABSTRACT: [&str; 3] = ["default", "static", "private"];
const PUBLIC: &str = "public";
const STATIC: &str = "static";

/// The nested types whose implied `static` the rule asks to write.
#[derive(Debug, Clone, Copy)]
pub struct ImpliedStatic {
    /// Whether a nested enum must say `static`.
    pub enum_flag: bool,
    /// Whether a nested interface must say `static`.
    pub interface_flag: bool,
    /// Whether a nested record must say `static`.
    pub record_flag: bool,
}

/// A nested type whose implied `static` is not written.
pub fn class_member_implied_modifier(flags: ImpliedStatic) -> FindBoxed {
    Box::new(move |root, _| {
        all_descendants(root)
            .into_iter()
            .filter(|node| node.kind == CLASS_BODY)
            .filter(|member| is_bad_nested(member, flags))
            .filter_map(|member| member.children.first())
            .map(|first| Hit::at(first.span))
            .collect()
    })
}

fn is_bad_nested(member: &SyntaxNode, flags: ImpliedStatic) -> bool {
    let declared = member
        .children
        .iter()
        .filter(|child| child.kind.to_lowercase().ends_with("memberdeclaration"))
        .flat_map(|child| child.children.iter());
    let wanted = declared.into_iter().any(|declaration| match declaration.kind.as_str() {
        "enumDeclaration" => flags.enum_flag,
        "interfaceDeclaration" => flags.interface_flag,
        "recordDeclaration" => flags.record_flag,
        _ => false,
    });
    wanted && !modifier_words(member, &CLASS_MODIFIERS).iter().any(|word| word == STATIC)
}

fn modifier_words(node: &SyntaxNode, kinds: &[&str]) -> Vec<String> {
    node.children
        .iter()
        .filter(|child| kinds.contains(&child.kind.as_str()))
        .map(|child| text(child).trim().to_owned())
        .collect()
}

/// The names of the options of `interface-member-implied-modifier` that are on.
#[derive(Debug, Clone)]
pub struct InterfaceFlags(pub BTreeSet<&'static str>);

impl InterfaceFlags {
    fn on(&self, name: &str) -> bool {
        self.0.contains(name)
    }
}

/// An interface member that leaves out a modifier the rule asks to write.
pub fn interface_member_implied_modifier(flags: InterfaceFlags) -> FindBoxed {
    Box::new(move |root, _| {
        let mut hits = Vec::new();
        for holder in all_descendants(root).into_iter().filter(|n| n.kind == INTERFACE_BODY) {
            let Some(first) = holder.children.first() else {
                continue;
            };
            let modifiers = modifier_words(holder, &INTERFACE_MODIFIERS);
            hits.extend(
                holder
                    .children
                    .iter()
                    .filter(|member| member.kind == MEMBER)
                    .filter_map(|member| member.children.first())
                    .filter(|declaration| is_bad_member(declaration, &modifiers, &flags))
                    .map(|_| Hit::at(first.span)),
            );
        }
        hits
    })
}

fn is_bad_member(declaration: &SyntaxNode, holder: &[String], flags: &InterfaceFlags) -> bool {
    let mut modifiers = holder.to_vec();
    let kind = declaration.kind.as_str();
    if METHOD_KINDS.contains(&kind) {
        modifiers.extend(modifier_words(declaration, &INTERFACE_MODIFIERS));
        return is_bad_method(declaration, &modifiers, flags);
    }
    let missing = |word: &str| !modifiers.iter().any(|m| m == word);
    if kind == "constDeclaration" {
        return (flags.on("public-field") && missing(PUBLIC))
            || (flags.on("static-field") && missing(STATIC))
            || (flags.on("final-field") && missing("final"));
    }
    NESTED_TYPES.contains(&kind)
        && ((flags.on("public-nested") && missing(PUBLIC))
            || (flags.on("static-nested") && missing(STATIC)))
}

fn is_bad_method(method: &SyntaxNode, modifiers: &[String], flags: &InterfaceFlags) -> bool {
    let has = |word: &str| modifiers.iter().any(|m| m == word);
    let public_missing = flags.on("public-method") && !has("private") && !has(PUBLIC);
    let bodyless = all_descendants(method).iter().any(|node| {
        node.kind == "methodBody" && node.children.iter().any(|child| child.kind == "';'")
    });
    let abstract_missing = flags.on("abstract-method")
        && bodyless
        && !NOT_ABSTRACT.iter().any(|word| has(word))
        && !has("abstract");
    public_missing || abstract_missing
}

/// An accessor of a record that overrides without `@Override`.
pub fn record_accessor_override() -> FindBoxed {
    Box::new(|root, _| {
        let mut hits = Vec::new();
        for visit in visits(root, &|kind| kind == "recordDeclaration") {
            let components = component_names(visit.node);
            for body in visit.node.children.iter().filter(|c| c.kind == "recordBody") {
                for member in body.children.iter().filter(|m| m.kind == CLASS_BODY) {
                    accessors(member, &components)
                        .into_iter()
                        .filter(|_| !has_override(member))
                        .for_each(|method| hits.push(Hit::at(method.span)));
                }
            }
        }
        hits
    })
}

pub(crate) fn component_names(record: &SyntaxNode) -> BTreeSet<String> {
    record
        .children
        .iter()
        .filter(|header| header.kind == "recordHeader")
        .flat_map(|header| header.children.iter())
        .flat_map(|list| list.children.iter())
        .filter(|component| component.kind == "recordComponent")
        .map(|component| {
            component
                .children
                .iter()
                .rfind(|child| child.kind == "identifier")
                .map(text)
                .unwrap_or_default()
        })
        .collect()
}

fn accessors<'a>(member: &'a SyntaxNode, components: &BTreeSet<String>) -> Vec<&'a SyntaxNode> {
    member
        .children
        .iter()
        .filter(|child| child.kind == "memberDeclaration")
        .flat_map(|child| child.children.iter())
        .filter(|child| child.kind == "methodDeclaration")
        .filter(|method| is_accessor(method, components))
        .collect()
}

fn is_accessor(method: &SyntaxNode, components: &BTreeSet<String>) -> bool {
    let named = method
        .children
        .iter()
        .filter(|child| child.kind == "identifier")
        .any(|child| components.contains(&text(child)));
    let no_parameters = method
        .children
        .iter()
        .filter(|child| child.kind == "formalParameters")
        .all(|child| text(child) == "()");
    named && no_parameters
}

fn has_override(member: &SyntaxNode) -> bool {
    modifier_words(member, &CLASS_MODIFIERS).iter().any(|word| word == "@Override")
}
