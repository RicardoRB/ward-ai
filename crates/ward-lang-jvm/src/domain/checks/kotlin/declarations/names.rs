//! The naming checks of functions, members and properties.
use super::{child, fill, words_of};
use crate::domain::checks::kotlin::support::children_of;
use std::collections::BTreeSet;
use ward_analysis_api::domain::ir::{SourceUnit, SyntaxNode};
use ward_analysis_engine::domain::check::{
    RuleCheck, Visit, first_descendant, spaced_text, text, visits,
};
use ward_analysis_engine::domain::regex::JavaRegex;
use ward_analysis_engine::domain::rule::RuleMatch;

const FUNCTION: &str = "functionDeclaration";
const PROPERTY: &str = "propertyDeclaration";
const SIMPLE: &str = "simpleIdentifier";
const TYPE: &str = "type";
const CLASS_BODY: &str = "classBody";
const MEMBER: &str = "classMemberDeclaration";
const VARIABLE: &str = "variableDeclaration";
const MODIFIERS: &str = "modifierList";
const OBJECTS: [&str; 2] = ["objectDeclaration", "companionObject"];
const FUNCTION_SKIP: [&str; 7] = [
    "modifierList",
    "functionModifierList",
    "annotation",
    "typeParameters",
    "receiverType",
    TYPE,
    "contextParameters",
];
const PROPERTY_SKIP: [&str; 7] = [
    "modifierList",
    "annotation",
    "type",
    "typeParameters",
    "typeConstraints",
    "getter",
    "setter",
];
const FILE_LEVEL: [&str; 3] = ["kotlinFile", "topLevelObject", "declaration"];

fn owned(kinds: &[&str]) -> BTreeSet<String> {
    kinds.iter().map(|k| (*k).to_owned()).collect()
}

/// Whether the declaration has the `override` modifier.
pub(crate) fn is_override(declaration: &SyntaxNode) -> bool {
    declaration
        .children
        .iter()
        .filter(|c| c.kind == MODIFIERS || c.kind == "functionModifierList")
        .any(|c| text(c).contains("override"))
}

/// Whether another declaration fixes the name of `declaration`: it carries `actual` (the name of
/// its `expect`) or `external` (the name of the host API), or it is a member of an external type.
pub(crate) fn has_fixed_name(declaration: &SyntaxNode, ancestors: &[&SyntaxNode]) -> bool {
    let external_or_actual = |node: &SyntaxNode| {
        node.children
            .iter()
            .filter(|c| c.kind == MODIFIERS || c.kind == "functionModifierList")
            .any(|list| spaced_text(list).split_whitespace().any(|word| word == "actual" || word == "external"))
    };
    external_or_actual(declaration) || ancestors.iter().any(|ancestor| external_or_actual(ancestor))
}

/// Checks the name of each function against a pattern, as detekt's `FunctionNaming` does. A
/// factory function, named after the type it returns or builds, is allowed as the Kotlin
/// conventions say, and so is an `override`, whose name the supertype fixes.
pub struct KotlinFunctionNameCheck {
    /// The regular expression the whole name must match.
    pub pattern: JavaRegex,
    /// The message; `{value}` is the name.
    pub message: String,
}

impl RuleCheck for KotlinFunctionNameCheck {
    fn matches(&self, root: &SyntaxNode, _unit: &SourceUnit) -> Vec<RuleMatch> {
        let skip = owned(&FUNCTION_SKIP);
        let mut found = Vec::new();
        for visit in visits(root, &|kind| kind == FUNCTION) {
            let Some(name) = first_descendant(visit.node, SIMPLE, &skip) else {
                continue;
            };
            let text = text(name);
            if !self.pattern.is_whole_match(&text)
                && !is_override(visit.node)
                && !has_fixed_name(visit.node, &visit.ancestors)
                && !is_factory(visit.node, &text)
            {
                found.push(RuleMatch::at(name.span, fill(&self.message, &text, "")));
            }
        }
        found
    }
}

/// A factory returns the type of its name, declared or built by its expression body. A composable
/// function is named like a type by the convention of Compose.
fn is_factory(function: &SyntaxNode, name: &str) -> bool {
    returns_its_name(function, name) || builds_its_name(function, name) || is_composable(function)
}

/// Whether an annotation before `fun` is `@Composable`.
fn is_composable(function: &SyntaxNode) -> bool {
    function
        .children
        .iter()
        .take_while(|part| text(part) != "fun")
        .any(|part| text(part).contains("@Composable"))
}

/// Whether the expression body of the function calls the constructor it is named after, or one
/// whose name starts with it (`Reader` and `ReaderOfLines(`).
fn builds_its_name(function: &SyntaxNode, name: &str) -> bool {
    children_of(function, "functionBody").iter().any(|body| {
        let text = spaced_text(body).replace(" (", "(");
        text.starts_with('=')
            && text.match_indices(name).any(|(at, _)| {
                text[at + name.len()..]
                    .trim_start_matches(|c: char| c.is_alphanumeric() || c == '_')
                    .starts_with('(')
            })
    })
}

/// Whether the declared result type, without arguments or nullability, is the name.
fn returns_its_name(function: &SyntaxNode, name: &str) -> bool {
    let parts = &function.children;
    (1..parts.len())
        .find(|&i| parts[i].kind == TYPE && text(&parts[i - 1]) == ":")
        .is_some_and(|i| {
            let declared = text(&parts[i]);
            let end = declared
                .find(|c: char| c == '<' || c == '?' || c.is_whitespace())
                .unwrap_or(declared.len());
            declared[..end] == *name
        })
}

/// Reports a function or property named like its class or object, ignoring case, as detekt's
/// `member-name-equals-class-name` does. A companion object's function that builds the class
/// (its return type is the class, or it has an expression body) is a factory and is not reported.
pub struct KotlinMemberNameCheck {
    /// Whether an `override` member is skipped.
    pub ignore_overridden: bool,
    /// The message reported at the member name.
    pub message: String,
}

impl RuleCheck for KotlinMemberNameCheck {
    fn matches(&self, root: &SyntaxNode, _unit: &SourceUnit) -> Vec<RuleMatch> {
        let mut out = Vec::new();
        for visit in visits(root, &|kind| {
            kind == "classDeclaration" || kind == "objectDeclaration"
        }) {
            let owner = visit.node;
            let is_interface = owner.children.iter().any(|c| c.kind == "'interface'");
            if let Some(name) = child(owner, SIMPLE).filter(|_| !is_interface) {
                self.check_body(owner, &text(name), &mut out);
            }
        }
        out
    }
}

impl KotlinMemberNameCheck {
    fn check_body(&self, owner: &SyntaxNode, name: &str, out: &mut Vec<RuleMatch>) {
        let Some(class_body) = child(owner, CLASS_BODY) else {
            return;
        };
        for member in children_of(class_body, MEMBER) {
            self.check_member(member, name, false, out);
        }
        if owner.kind == "classDeclaration" {
            let companions = children_of(class_body, MEMBER)
                .into_iter()
                .filter_map(|member| child(member, "companionObject"))
                .filter_map(|companion| child(companion, CLASS_BODY));
            for body in companions {
                for member in children_of(body, MEMBER) {
                    self.check_member(member, name, true, out);
                }
            }
        }
    }

    fn check_member(
        &self,
        member: &SyntaxNode,
        class_name: &str,
        companion: bool,
        out: &mut Vec<RuleMatch>,
    ) {
        let Some(declaration) = member
            .children
            .iter()
            .find(|c| c.kind == FUNCTION || c.kind == PROPERTY)
        else {
            return;
        };
        if self.ignore_overridden && is_override(declaration) {
            return;
        }
        let Some(name) = member_name(declaration) else {
            return;
        };
        let factory =
            companion && declaration.kind == FUNCTION && builds_class(declaration, class_name);
        if text(name).to_lowercase() == class_name.to_lowercase() && !factory {
            out.push(RuleMatch::at(name.span, self.message.clone()));
        }
    }
}

fn member_name(declaration: &SyntaxNode) -> Option<&SyntaxNode> {
    if declaration.kind == FUNCTION {
        return child(declaration, "identifier");
    }
    child(declaration, VARIABLE).and_then(|variable| child(variable, SIMPLE))
}

fn builds_class(function: &SyntaxNode, class_name: &str) -> bool {
    let mut return_type = None;
    let mut after_parameters = false;
    for c in &function.children {
        after_parameters = after_parameters || c.kind == "functionValueParameters";
        if after_parameters && c.kind == TYPE {
            return_type = Some(c);
        }
    }
    match return_type {
        Some(declared) => text(declared) == class_name,
        None => child(function, "functionBody")
            .and_then(|body| child(body, "block"))
            .is_none(),
    }
}

/// Reports a property of an `object` or a companion object whose name does not match the pattern
/// of its kind, as detekt's `object-property-naming` does: constants (`const val`), private
/// properties and other properties each have their own pattern.
pub struct KotlinObjectPropertyCheck {
    /// The pattern of a constant.
    pub constant: JavaRegex,
    /// The pattern of any other property.
    pub property: JavaRegex,
    /// The pattern of a private property.
    pub private: JavaRegex,
    /// The message; `{value}` is the name.
    pub message: String,
}

impl RuleCheck for KotlinObjectPropertyCheck {
    fn matches(&self, root: &SyntaxNode, _unit: &SourceUnit) -> Vec<RuleMatch> {
        visits(root, &|kind| OBJECTS.contains(&kind))
            .into_iter()
            .filter_map(|visit| child(visit.node, CLASS_BODY))
            .flat_map(|body| children_of(body, MEMBER))
            .filter_map(|member| self.check_property(member))
            .collect()
    }
}

impl KotlinObjectPropertyCheck {
    fn check_property(&self, member: &SyntaxNode) -> Option<RuleMatch> {
        let property = child(member, PROPERTY)?;
        let name = child(property, VARIABLE).and_then(|v| child(v, SIMPLE))?;
        let words = words_of(property, |kind| kind == MODIFIERS);
        let pattern = if words.iter().any(|w| w == "const") {
            &self.constant
        } else if words.iter().any(|w| w == "private") {
            &self.private
        } else {
            &self.property
        };
        let text = text(name);
        (!pattern.is_whole_match(&text))
            .then(|| RuleMatch::at(name.span, fill(&self.message, &text, "")))
    }
}

/// Checks the name of a property that is not in an object, as detekt's naming rules and ktlint
/// do: a constant and an `override` keep their name, a private property may be a conventional
/// `_backing` name, a private top-level property may also start with a capital letter, a top-level
/// property may be written in upper case with underscores, and `_` names a value nobody reads.
pub struct KotlinPropertyNameCheck {
    /// The regular expression the whole name must match.
    pub pattern: JavaRegex,
    /// The message; `{value}` is the name.
    pub message: String,
    /// Whether local values are left to the rules of local names.
    pub members_only: bool,
}

/// Whether a property is a `val` or `var` of a block, which is a local value.
fn is_local(visit: &Visit) -> bool {
    visit.ancestors.iter().rev().nth(1).is_some_and(|a| a.kind == "statement")
}

impl RuleCheck for KotlinPropertyNameCheck {
    fn matches(&self, root: &SyntaxNode, _unit: &SourceUnit) -> Vec<RuleMatch> {
        let skip = owned(&PROPERTY_SKIP);
        visits(root, &|kind| kind == PROPERTY)
            .into_iter()
            .filter(|visit| {
                visit
                    .ancestors
                    .iter()
                    .all(|a| !OBJECTS.contains(&a.kind.as_str()))
                    && !(self.members_only && is_local(visit))
            })
            .filter_map(|visit| self.check(&visit, &skip))
            .collect()
    }
}

impl KotlinPropertyNameCheck {
    fn check(&self, visit: &Visit, skip: &BTreeSet<String>) -> Option<RuleMatch> {
        let words = words_of(visit.node, |kind| kind == MODIFIERS);
        let has = |word: &str| words.iter().any(|w| w == word);
        let name = first_descendant(visit.node, SIMPLE, skip)?;
        if has("const") || has("override") || has("actual") || has("external") {
            return None;
        }
        let text = text(name);
        let top_level = visit
            .ancestors
            .iter()
            .all(|a| FILE_LEVEL.contains(&a.kind.as_str()));
        (!self.accepts(&text, has("private"), top_level))
            .then(|| RuleMatch::at(name.span, fill(&self.message, &text, "")))
    }

    fn accepts(&self, name: &str, is_private: bool, top_level: bool) -> bool {
        if self.pattern.is_whole_match(name) || name == "_" {
            return true;
        }
        if top_level && is_screaming(name) {
            return true;
        }
        if !is_private {
            return false;
        }
        if top_level {
            is_capitalized(name)
        } else {
            is_backing(name)
        }
    }
}

/// `[A-Z][A-Z0-9_]*`, the name of a top-level value that holds deeply immutable data.
fn is_screaming(name: &str) -> bool {
    let mut chars = name.chars();
    chars.next().is_some_and(|c| c.is_ascii_uppercase())
        && chars.all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_')
}

/// `[A-Z][A-Za-z0-9_]*`.
fn is_capitalized(name: &str) -> bool {
    let mut chars = name.chars();
    chars.next().is_some_and(|c| c.is_ascii_uppercase())
        && chars.all(|c| c.is_ascii_alphanumeric() || c == '_')
}

/// `_[a-z][a-zA-Z0-9]*`.
fn is_backing(name: &str) -> bool {
    let mut chars = name.chars();
    chars.next() == Some('_')
        && chars.next().is_some_and(|c| c.is_ascii_lowercase())
        && chars.all(|c| c.is_ascii_alphanumeric())
}
