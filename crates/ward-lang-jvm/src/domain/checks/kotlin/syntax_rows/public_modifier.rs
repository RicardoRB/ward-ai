//! `public` where Kotlin gives it anyway. A file written for explicit API mode needs it, and on an
//! override it widens a member that is `protected` or `internal` above.
use super::callee::{class_body, declarations, name_of};
use super::scopes::{CLASS_LIKE, declarations_of_file, declares_under};
use super::{Options, child, has_modifier, has_token};
use std::collections::{HashMap, HashSet};
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::{Visit, text, visits};
use ward_analysis_engine::domain::rule::RuleMatch;

/// How many supertypes are followed; a longer chain is taken for a cycle.
const DEPTH: usize = 16;
/// The members of `Any`, which are public, so no class can narrow them.
const OF_ANY: [&str; 3] = ["equals", "hashCode", "toString"];
const NARROWER: [&str; 2] = ["protected", "internal"];

/// A `public` modifier that changes nothing.
#[must_use]
pub fn redundant_public(root: &SyntaxNode, options: &Options) -> Vec<RuleMatch> {
    // A file whose top-level declarations all state a visibility is written for explicit API mode;
    // the build file that turns the mode on is not a source.
    if declarations_of_file(root).all(states_visibility) {
        return Vec::new();
    }
    let classes = Classes::of(root);
    visits(root, &|kind| kind == "visibilityModifier")
        .into_iter()
        .filter(|visit| text(visit.node) == "public" && !widens(&classes, visit))
        .map(|visit| RuleMatch::at(visit.node.span, options.say("")))
        .collect()
}

fn states_visibility(declaration: &SyntaxNode) -> bool {
    declaration
        .children
        .iter()
        .filter(|c| c.kind == "modifierList" || c.kind == "functionModifierList")
        .any(|list| {
            !visits(list, &|kind| matches!(kind, "visibilityModifier" | "platformModifier")).is_empty()
        })
}

/// Whether the declaration that the modifier belongs to is an override that no look at the types of
/// the file shows to override public members only.
fn widens(classes: &Classes<'_>, visit: &Visit) -> bool {
    let Some(at) = visit
        .ancestors
        .iter()
        .rposition(|node| matches!(node.kind.as_str(), "functionDeclaration" | "propertyDeclaration" | "classParameter"))
    else {
        return false;
    };
    let declaration = visit.ancestors[at];
    if !has_modifier(declaration, "override") {
        return false;
    }
    let name = member_name(declaration);
    let Some(class) = visit.ancestors[..at].iter().rfind(|node| CLASS_LIKE.contains(&node.kind.as_str())) else {
        return true;
    };
    !OF_ANY.contains(&name.as_str()) && !public_above(classes, class, &name, DEPTH)
}

fn member_name(declaration: &SyntaxNode) -> String {
    if declaration.kind != "propertyDeclaration" {
        return name_of(declaration);
    }
    declaration
        .children
        .iter()
        .find(|c| c.kind == "variableDeclaration")
        .map_or_else(|| name_of(declaration), name_of)
}

/// Whether every member `name` that the supertypes of `class` give it is public. A class of another
/// file may declare a protected one; an interface cannot.
fn public_above(classes: &Classes<'_>, class: &SyntaxNode, name: &str, depth: usize) -> bool {
    let Some(depth) = depth.checked_sub(1) else {
        return false;
    };
    // Without a primary constructor the superclass is written like an interface.
    let constructed_below = classes.constructing.contains(&class.span.start_offset())
        && child(class, "primaryConstructor").is_none();
    specifiers(class).into_iter().all(|specifier| {
        let call = !visits(specifier, &|kind| kind == "constructorInvocation").is_empty();
        match classes.named(&type_name(specifier)) {
            Some(above) => match own_visibility(above, name) {
                Own::Public => true,
                Own::Narrower => false,
                Own::Inherited => public_above(classes, above, name, depth),
            },
            None => !call && !constructed_below,
        }
    })
}

fn specifiers(class: &SyntaxNode) -> Vec<&SyntaxNode> {
    class
        .children
        .iter()
        .flat_map(|part| match part.kind.as_str() {
            "delegationSpecifiers" => part.children.iter().filter(|c| c.kind == "delegationSpecifier").collect(),
            "delegationSpecifier" => vec![part],
            _ => Vec::new(),
        })
        .collect()
}

/// The simple name of the type a delegation specifier names.
fn type_name(specifier: &SyntaxNode) -> String {
    let written = text(specifier);
    let head = written.split(['(', '<']).next().unwrap_or_default();
    let head = head.split(" by ").next().unwrap_or_default().trim();
    head.rsplit('.').next().unwrap_or_default().to_owned()
}

/// The classes and interfaces of a file, read in one walk for all its members.
struct Classes<'a> {
    /// By name, with none for a name that more than one has.
    by_name: HashMap<String, Option<&'a SyntaxNode>>,
    /// Where the classes start that hold a secondary constructor.
    constructing: HashSet<usize>,
}

impl<'a> Classes<'a> {
    fn of(root: &'a SyntaxNode) -> Self {
        let mut classes = Self { by_name: HashMap::new(), constructing: HashSet::new() };
        for visit in visits(root, &|kind| matches!(kind, "classDeclaration" | "secondaryConstructor")) {
            if visit.node.kind == "classDeclaration" {
                let node = visit.node;
                classes.by_name.entry(name_of(node)).and_modify(|found| *found = None).or_insert(Some(node));
            } else {
                classes.constructing.extend(visit.ancestors.iter().map(|above| above.span.start_offset()));
            }
        }
        classes
    }

    /// The one class or interface of that name that the file declares.
    fn named(&self, name: &str) -> Option<&'a SyntaxNode> {
        self.by_name.get(name).copied().flatten()
    }
}

/// What a class itself says of the visibility of its member `name`.
enum Own {
    Public,
    Narrower,
    /// It declares none, or one that keeps the visibility of the member it overrides.
    Inherited,
}

fn own_visibility(class: &SyntaxNode, name: &str) -> Own {
    let parameters = child(class, "primaryConstructor")
        .into_iter()
        .flat_map(|constructor| visits(constructor, &|kind| kind == "classParameter"))
        .map(|visit| visit.node)
        .filter(|p| (has_token(p, "val") || has_token(p, "var")) && name_of(p) == name);
    let members = class_body(class).flat_map(declarations).filter(|member| match member.kind.as_str() {
        "propertyDeclaration" => declares_under(member, name),
        _ => name_of(member) == name,
    });
    let mut found = Own::Inherited;
    for member in parameters.chain(members) {
        if NARROWER.iter().any(|word| has_modifier(member, word)) {
            return Own::Narrower;
        }
        if has_modifier(member, "public") || !has_modifier(member, "override") {
            found = Own::Public;
        }
    }
    found
}
