//! The TypeScript declaration checks of Biome: implicit `any` variables and misleading
//! instantiators.

use super::tree::{child_of_kind, has_child, has_token};
use ward_analysis_api::domain::ir::{SourceUnit, SyntaxNode};
use ward_analysis_engine::domain::check::{RuleCheck, text, visits};
use ward_analysis_engine::domain::rule::RuleMatch;

/// Reports the first variable of a non-const declaration that has neither an initializer nor a
/// type annotation, at the variable, in a TypeScript file that is not a definition file.
#[derive(Debug, Clone)]
pub struct ImplicitAnyLetCheck {
    message: String,
}

fn is_const(statement: &SyntaxNode) -> bool {
    statement
        .children
        .iter()
        .filter(|child| child.kind == "varModifier")
        .any(|modifier| text(modifier) == "const")
}

/// The first declaration with neither an initializer nor an annotation, if any.
fn untyped(statement: &SyntaxNode) -> Option<&SyntaxNode> {
    statement
        .children
        .iter()
        .filter(|child| child.kind == "variableDeclarationList")
        .flat_map(|list| list.children.iter())
        .filter(|child| child.kind == "variableDeclaration")
        .find(|declaration| {
            !has_token(declaration, "=") && !has_child(declaration, "typeAnnotation")
        })
}

impl ImplicitAnyLetCheck {
    /// The check with the message of each finding.
    #[must_use]
    pub const fn new(message: String) -> Self {
        Self { message }
    }
}

impl RuleCheck for ImplicitAnyLetCheck {
    fn matches(&self, root: &SyntaxNode, unit: &SourceUnit) -> Vec<RuleMatch> {
        if unit.path().ends_with(".d.ts") {
            return Vec::new();
        }
        visits(root, &|kind| kind == "variableStatement")
            .into_iter()
            .filter(|visit| !is_const(visit.node))
            .filter_map(|visit| untyped(visit.node))
            .map(|declaration| RuleMatch::at(declaration.span, self.message.clone()))
            .collect()
    }
}

const INTERFACE: &str = "interfaceDeclaration";
const CLASS: &str = "classDeclaration";
const TYPE_ALIAS: &str = "typeAliasDeclaration";
const METHOD: &str = "methodSignature";
const NAME: &str = "propertyName";
const CALL_SIGNATURE: &str = "callSignature";
const CONSTRUCTOR: &str = "constructor";

/// Reports a construct signature or a method that reads as an instantiator or a constructor in an
/// interface, class or type alias, at the member. An interface or class reports its first such
/// member; a type alias reports only when its first method is named constructor.
#[derive(Debug, Clone)]
pub struct MisleadingInstantiatorCheck {
    message: String,
}

/// The text of the first child of `kind`, empty when there is none.
fn text_of(node: &SyntaxNode, kind: &str) -> String {
    child_of_kind(node, kind).map(text).unwrap_or_default()
}

/// The members of the declaration's body, in order.
fn members(node: &SyntaxNode) -> Vec<&SyntaxNode> {
    visits(node, &|kind| kind == "typeMember")
        .into_iter()
        .map(|visit| visit.node)
        .collect()
}

/// Whether the signature's return type is the declaring name, optionally generic, or this.
fn returns_instance(signature: &SyntaxNode, name: &str) -> bool {
    child_of_kind(signature, "typeAnnotation")
        .and_then(|annotation| child_of_kind(annotation, "type_"))
        .map(text)
        .is_some_and(|text| text == "this" || text == name || text.starts_with(&format!("{name}<")))
}

fn interface_member(member: &SyntaxNode, name: &str) -> bool {
    child_of_kind(member, "constructSignature").map_or_else(
        || child_of_kind(member, METHOD).is_some_and(|method| text_of(method, NAME) == CONSTRUCTOR),
        |construct| returns_instance(construct, name),
    )
}

fn interface_finding(declaration: &SyntaxNode) -> Option<&SyntaxNode> {
    let name = text_of(declaration, "identifier");
    members(declaration)
        .into_iter()
        .find(|member| interface_member(member, &name))
}

fn is_new_member(member: &SyntaxNode, name: &str) -> bool {
    member.kind == "propertyMemberDeclaration"
        && text_of(member, NAME) == "new"
        && !has_child(member, "functionBody")
        && child_of_kind(member, CALL_SIGNATURE).is_some_and(|sig| returns_instance(sig, name))
}

fn class_finding(declaration: &SyntaxNode) -> Option<&SyntaxNode> {
    let name = text_of(declaration, "identifier");
    declaration
        .children
        .iter()
        .filter(|child| child.kind == "classTail")
        .flat_map(|tail| tail.children.iter())
        .filter(|element| element.kind == "classElement")
        .flat_map(|element| element.children.iter())
        .find(|member| is_new_member(member, &name))
}

fn alias_finding(alias: &SyntaxNode) -> Option<&SyntaxNode> {
    let type_ = child_of_kind(alias, "type_")?;
    let method = members(type_)
        .into_iter()
        .find_map(|member| child_of_kind(member, METHOD))?;
    (text_of(method, NAME) == CONSTRUCTOR).then_some(method)
}

fn finding(declaration: &SyntaxNode) -> Option<&SyntaxNode> {
    match declaration.kind.as_str() {
        INTERFACE => interface_finding(declaration),
        CLASS => class_finding(declaration),
        _ => alias_finding(declaration),
    }
}

impl MisleadingInstantiatorCheck {
    /// The check with the message of each finding.
    #[must_use]
    pub const fn new(message: String) -> Self {
        Self { message }
    }
}

impl RuleCheck for MisleadingInstantiatorCheck {
    fn matches(&self, root: &SyntaxNode, _unit: &SourceUnit) -> Vec<RuleMatch> {
        visits(root, &|kind| matches!(kind, INTERFACE | CLASS | TYPE_ALIAS))
            .into_iter()
            .filter_map(|visit| finding(visit.node))
            .map(|member| RuleMatch::at(member.span, self.message.clone()))
            .collect()
    }
}
