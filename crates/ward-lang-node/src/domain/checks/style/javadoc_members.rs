//! The checks of the javadoc of a member: the function tags a field or a type carries, and the
//! methods and fields that have no comment.

use super::javadoc::{exported, is_line_comment, keywords_start, leaf_text};
use super::javadoc_tags::{documented_type_parameters, function_tags, tag_match};
use super::tree::{COMMENT, first_identifier, first_leaf, is_javadoc, is_nonempty};
use ward_analysis_api::domain::ir::{SourceUnit, SyntaxNode};
use ward_analysis_engine::domain::check::{RuleCheck, Sources, text, visits};
use ward_analysis_engine::domain::rule::RuleMatch;

/// What a declaration is, for the rules that ask for a comment on it or limit its tags.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Shape {
    Field,
    Method,
    Type,
    Function,
    Generic,
}

/// A declaration, with the offset of the type that holds it.
struct Declaration<'t> {
    node: &'t SyntaxNode,
    shape: Shape,
    owner: Option<usize>,
}

/// The tokens and comments of a file in source order, and its declarations.
#[derive(Default)]
struct Gathered<'t> {
    leaves: Vec<&'t SyntaxNode>,
    declarations: Vec<Declaration<'t>>,
}

fn child<'t>(node: &'t SyntaxNode, kind: &str) -> Option<&'t SyntaxNode> {
    node.children.iter().find(|part| part.kind == kind)
}

fn descendant(node: &SyntaxNode, test: &dyn Fn(&SyntaxNode) -> bool) -> bool {
    test(node) || node.children.iter().any(|child| descendant(child, test))
}

/// Whether a function sits anywhere below the node: its value, its type or its signature.
fn holds_function(node: &SyntaxNode) -> bool {
    descendant(node, &|part| {
        matches!(
            part.kind.as_str(),
            "anonymousFunction" | "arrowFunctionDeclaration" | "functionType" | "callSignature"
        )
    })
}

/// Whether the type declares data: an interface with no call signature, an enum, a type alias that
/// holds no function type.
fn is_plain_type(node: &SyntaxNode) -> bool {
    match node.kind.as_str() {
        "interfaceDeclaration" => !descendant(node, &|part| {
            part.kind == "typeMember"
                && part.children.first().is_some_and(|first| {
                    matches!(first.kind.as_str(), "callSignature" | "constructSignature")
                })
        }),
        "typeAliasDeclaration" => !holds_function(node),
        _ => true,
    }
}

fn shape_of_member(element: &SyntaxNode) -> Option<Shape> {
    let member = element.children.iter().find(|child| MEMBERS.contains(&child.kind.as_str()))?;
    let accessor = member
        .children
        .iter()
        .any(|child| matches!(child.kind.as_str(), "getAccessor" | "setAccessor" | "getter" | "setter"));
    if accessor {
        return None;
    }
    if member.kind == "methodDefinition" && names_constructor(member) {
        return None;
    }
    if member.kind == "methodDefinition" || member.children.iter().any(|child| child.kind == "callSignature") {
        return Some(Shape::Method);
    }
    (!holds_function(member)).then_some(Shape::Field)
}

/// Whether the method of a JavaScript class is its constructor.
fn names_constructor(method: &SyntaxNode) -> bool {
    method
        .children
        .first()
        .and_then(first_identifier)
        .is_some_and(|name| leaf_text(name) == "constructor")
}

/// The kinds of a class member's own node: TypeScript has one, JavaScript has one for each form.
const MEMBERS: [&str; 3] = ["propertyMemberDeclaration", "methodDefinition", "fieldDefinition"];

fn shape_of_type_member(member: &SyntaxNode) -> Option<Shape> {
    let part = member.children.first()?;
    match part.kind.as_str() {
        "methodSignature" => Some(Shape::Method),
        "propertySignatur" if !holds_function(part) => Some(Shape::Field),
        _ => None,
    }
}

impl<'t> Gathered<'t> {
    fn collect(&mut self, node: &'t SyntaxNode, owner: Option<usize>) {
        let shape = match node.kind.as_str() {
            "classElement" => shape_of_member(node),
            "typeMember" => shape_of_type_member(node),
            "interfaceDeclaration" | "enumDeclaration" | "typeAliasDeclaration" if is_plain_type(node) => {
                Some(Shape::Type)
            }
            "functionDeclaration" => Some(Shape::Function),
            _ => None,
        };
        if let Some(shape) = shape {
            self.declarations.push(Declaration { node, shape, owner });
        }
        let generic = matches!(node.kind.as_str(), "classDeclaration" | "interfaceDeclaration" | "typeAliasDeclaration");
        if generic && child(node, "typeParameters").is_some() {
            self.declarations.push(Declaration { node, shape: Shape::Generic, owner });
        }
        if node.kind == COMMENT || node.children.is_empty() {
            if is_nonempty(node) {
                self.leaves.push(node);
            }
            return;
        }
        let inner = if matches!(node.kind.as_str(), "classDeclaration" | "interfaceDeclaration") {
            Some(first_leaf(node).span.start_offset())
        } else {
            owner
        };
        for child in &node.children {
            self.collect(child, inner);
        }
    }

    fn sorted(mut self) -> Self {
        self.leaves.sort_by_key(|leaf| leaf.span.start_offset());
        self
    }

    fn position(&self, offset: usize) -> Option<usize> {
        self.leaves
            .binary_search_by_key(&offset, |leaf| leaf.span.start_offset())
            .ok()
    }

    /// The javadoc directly before the declaration, past the keywords and the line comments.
    fn doc_of(&self, declaration: &Declaration<'_>) -> Option<&'t SyntaxNode> {
        let position = self.position(first_leaf(declaration.node).span.start_offset())?;
        let mut before = keywords_start(&self.leaves, position);
        while before > 0 && is_line_comment(self.leaves[before - 1]) {
            before -= 1;
        }
        before
            .checked_sub(1)
            .map(|at| self.leaves[at])
            .filter(|leaf| is_javadoc(leaf))
    }

    /// Whether the declaration, or the type that holds it, is exported.
    fn is_exported(&self, declaration: &Declaration<'_>) -> bool {
        let offset = declaration
            .owner
            .unwrap_or_else(|| first_leaf(declaration.node).span.start_offset());
        self.position(offset).is_some_and(|position| exported(&self.leaves, position))
    }
}

/// Whether the member is private, protected or an override: not a part of the API a reader calls.
fn is_internal(node: &SyntaxNode) -> bool {
    let Some(member) = node.children.iter().find(|child| MEMBERS.contains(&child.kind.as_str())) else {
        return false;
    };
    member
        .children
        .iter()
        .take_while(|part| {
            !matches!(
                part.kind.as_str(),
                "callSignature" | "initializer" | "typeAnnotation" | "'('" | "functionBody"
            )
        })
        .any(|part| {
            descendant(part, &|inner| {
                inner.kind == "privateIdentifier"
                    || inner.kind == "'override'"
                    || (inner.kind == "accessibilityModifier" && leaf_text(inner) != "public")
            })
        })
}

/// Which declaration a comment check looks at.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Target {
    /// A property of a class or interface.
    Field,
    /// A class, interface, enum or type alias.
    Type,
    /// A function or method.
    Callable,
}

/// Reports a function tag (`@param`, `@returns`, `@throws`, `@yields`) in the comment of a field
/// or of a type that is no function.
#[derive(Debug, Clone)]
pub struct MisplacedTagsCheck {
    target: Target,
    message: String,
}

impl MisplacedTagsCheck {
    /// The check for fields or for types; `{value}` in the message is the tag.
    #[must_use]
    pub const fn new(target: Target, message: String) -> Self {
        Self { target, message }
    }

    fn wanted(&self, shape: Shape) -> bool {
        match self.target {
            Target::Field => shape == Shape::Field,
            Target::Type => shape == Shape::Type,
            Target::Callable => false,
        }
    }
}

impl RuleCheck for MisplacedTagsCheck {
    fn matches(&self, root: &SyntaxNode, _unit: &SourceUnit) -> Vec<RuleMatch> {
        let mut gathered = Gathered::default();
        gathered.collect(root, None);
        let gathered = gathered.sorted();
        let mut found = Vec::new();
        for declaration in gathered.declarations.iter().filter(|d| self.wanted(d.shape)) {
            let Some(comment) = gathered.doc_of(declaration) else {
                continue;
            };
            for (line, tag) in function_tags(comment) {
                found.extend(tag_match(comment, &line, &tag, &self.message));
            }
        }
        found
    }
}

/// Reports an exported function, a public method or a public field that has no javadoc.
#[derive(Debug, Clone)]
pub struct MissingMemberDocCheck {
    target: Target,
    message: String,
}

impl MissingMemberDocCheck {
    /// The check for methods and functions or for fields.
    #[must_use]
    pub const fn new(target: Target, message: String) -> Self {
        Self { target, message }
    }

    fn wanted(&self, declaration: &Declaration<'_>) -> bool {
        match (self.target, declaration.shape) {
            (Target::Callable, Shape::Function) => true,
            (Target::Callable, Shape::Method) | (Target::Field, Shape::Field) => {
                declaration.owner.is_some() && !is_internal(declaration.node)
            }
            _ => false,
        }
    }
}

impl RuleCheck for MissingMemberDocCheck {
    fn matches(&self, root: &SyntaxNode, unit: &SourceUnit) -> Vec<RuleMatch> {
        let mut gathered = Gathered::default();
        gathered.collect(root, None);
        let gathered = gathered.sorted();
        // The methods of a class in a declaration file are ambient: they describe other code.
        let ambient = !Sources::Implementation.admits(unit.path());
        gathered
            .declarations
            .iter()
            .filter(|declaration| !(ambient && declaration.shape == Shape::Method && declaration.node.kind == "classElement"))
            .filter(|declaration| self.wanted(declaration) && gathered.is_exported(declaration))
            .filter(|declaration| gathered.doc_of(declaration).is_none())
            .map(|declaration| RuleMatch::at(declaration.node.span, self.message.clone()))
            .collect()
    }
}

/// Reports a type with a doc comment whose `@template` tags miss a type parameter or name one the
/// type does not have.
#[derive(Debug, Clone)]
pub struct TypeParametersCheck {
    message: String,
}

impl TypeParametersCheck {
    /// The check; `{value}` of the message describes the problem.
    #[must_use]
    pub const fn new(message: String) -> Self {
        Self { message }
    }
}

impl RuleCheck for TypeParametersCheck {
    fn matches(&self, root: &SyntaxNode, _unit: &SourceUnit) -> Vec<RuleMatch> {
        let mut gathered = Gathered::default();
        gathered.collect(root, None);
        let gathered = gathered.sorted();
        let mut found = Vec::new();
        for declaration in gathered.declarations.iter().filter(|d| d.shape == Shape::Generic) {
            let Some(comment) = gathered.doc_of(declaration) else {
                continue;
            };
            let documented = documented_type_parameters(comment);
            let Some(list) = child(declaration.node, "typeParameters") else {
                continue;
            };
            let parameters: Vec<(String, &SyntaxNode)> = visits(list, &|kind| kind == "typeParameter")
                .into_iter()
                .filter_map(|visit| {
                    let name = child(visit.node, "identifier")?;
                    Some((text(name), name))
                })
                .collect();
            for (name, node) in &parameters {
                if !documented.contains(name) {
                    let problem = format!("no @template tag documents the type parameter {name}");
                    found.push(RuleMatch::at(node.span, self.message.replace("{value}", &problem)));
                }
            }
            for name in documented.iter().filter(|name| !parameters.iter().any(|(own, _)| own == *name)) {
                let problem = format!("the @template tag for {name} names no type parameter of this declaration");
                found.push(RuleMatch::at(comment.span, self.message.replace("{value}", &problem)));
            }
        }
        found
    }
}
