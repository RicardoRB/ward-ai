//! The checks of what a project forbids in its own configuration: modules to import, JSX elements
//! to render and properties to read. Each rule reports nothing until the project lists something.

use ward_analysis_api::domain::ir::{SourceUnit, Span, SyntaxNode};
use ward_analysis_engine::domain::check::{RuleCheck, leaf_text, leaves, text, visits};
use ward_analysis_engine::domain::regex::JavaRegex;
use ward_analysis_engine::domain::rule::RuleMatch;

const SINGLE: &str = "singleExpression";

/// The files an entry applies to: the ones `paths` match (every file when empty) except those
/// `exclude_paths` match.
#[derive(Debug, Clone)]
pub struct PathScope {
    paths: Vec<JavaRegex>,
    exclude_paths: Vec<JavaRegex>,
}

impl PathScope {
    /// The scope of the two glob lists.
    #[must_use]
    pub const fn new(paths: Vec<JavaRegex>, exclude_paths: Vec<JavaRegex>) -> Self {
        Self { paths, exclude_paths }
    }

    fn applies_to(&self, path: &str) -> bool {
        let path = path.replace('\\', "/");
        let path = path.trim_start_matches("./");
        (self.paths.is_empty() || self.paths.iter().any(|glob| glob.is_whole_match(path)))
            && !self.exclude_paths.iter().any(|glob| glob.is_whole_match(path))
    }
}

fn fill(message: Option<&String>, fallback: &str, value: &str) -> String {
    message.map_or_else(|| fallback.replace("{value}", value), Clone::clone)
}

fn unquoted(literal: &str) -> &str {
    literal.trim_matches(['\'', '"', '`'])
}

/// One module a project forbids: its name or a pattern of names, the exports it forbids (all when
/// empty) and the message to give.
#[derive(Debug, Clone)]
pub struct RestrictedModule {
    name: Option<String>,
    pattern: Option<JavaRegex>,
    names: Vec<String>,
    message: Option<String>,
    scope: PathScope,
}

impl RestrictedModule {
    /// A forbidden module, given by `name` or by `pattern`.
    #[must_use]
    pub const fn new(name: Option<String>, pattern: Option<JavaRegex>, names: Vec<String>, message: Option<String>, scope: PathScope) -> Self {
        Self { name, pattern, names, message, scope }
    }

    fn matches_module(&self, module: &str) -> bool {
        self.name.as_deref() == Some(module) || self.pattern.as_ref().is_some_and(|glob| glob.is_whole_match(module))
    }
}

/// Reports an import or an export-from of a module the project lists, or of the listed exports of it.
#[derive(Debug, Clone)]
pub struct RestrictedImportsCheck {
    modules: Vec<RestrictedModule>,
    message: String,
}

impl RestrictedImportsCheck {
    /// The check of the listed modules.
    #[must_use]
    pub const fn new(modules: Vec<RestrictedModule>, message: String) -> Self {
        Self { modules, message }
    }
}

/// The exports an import or export statement names, with the span of each: `default`, `*` for a
/// namespace, and the exported name of each listed binding.
fn named_exports(block: &SyntaxNode) -> Vec<(String, Span)> {
    let mut found = Vec::new();
    for part in &block.children {
        match part.kind.as_str() {
            "importDefault" => found.push(("default".to_owned(), part.span)),
            "importNamespace" => found.push(("*".to_owned(), part.span)),
            "importModuleItems" | "exportModuleItems" => found.extend(
                part.children
                    .iter()
                    .filter(|item| item.kind == "importAliasName" || item.kind == "exportAliasName")
                    .filter_map(|item| item.children.first().map(|name| (text(name), item.span))),
            ),
            _ => {}
        }
    }
    found
}

impl RuleCheck for RestrictedImportsCheck {
    fn matches(&self, root: &SyntaxNode, unit: &SourceUnit) -> Vec<RuleMatch> {
        let active: Vec<&RestrictedModule> = self.modules.iter().filter(|module| module.scope.applies_to(unit.path())).collect();
        if active.is_empty() {
            return Vec::new();
        }
        let mut found = Vec::new();
        for visit in visits(root, &|kind| kind == "importFrom") {
            let Some(literal) = visit.node.children.iter().find(|part| part.kind == "StringLiteral") else { continue };
            let module = unquoted(leaf_text(literal)).to_owned();
            let exports = visit.parent().map(named_exports).unwrap_or_default();
            for entry in active.iter().filter(|entry| entry.matches_module(&module)) {
                if entry.names.is_empty() {
                    found.push(RuleMatch::at(literal.span, fill(entry.message.as_ref(), &self.message, &module)));
                    continue;
                }
                for (name, span) in &exports {
                    if *name == "*" || entry.names.contains(name) {
                        found.push(RuleMatch::at(*span, fill(entry.message.as_ref(), &self.message, &format!("{module}: {name}"))));
                    }
                }
            }
        }
        found
    }
}

/// One JSX element a project forbids, with the message to give.
#[derive(Debug, Clone)]
pub struct RestrictedElement {
    name: String,
    message: Option<String>,
    scope: PathScope,
}

impl RestrictedElement {
    /// A forbidden element.
    #[must_use]
    pub const fn new(name: String, message: Option<String>, scope: PathScope) -> Self {
        Self { name, message, scope }
    }
}

/// Reports a JSX element, or a `createElement` call with the name as a string, that the project lists.
#[derive(Debug, Clone)]
pub struct RestrictedElementsCheck {
    elements: Vec<RestrictedElement>,
    message: String,
}

impl RestrictedElementsCheck {
    /// The check of the listed elements.
    #[must_use]
    pub const fn new(elements: Vec<RestrictedElement>, message: String) -> Self {
        Self { elements, message }
    }

    fn reported(&self, active: &[&RestrictedElement], name: &str, span: Span) -> Option<RuleMatch> {
        let entry = active.iter().find(|entry| entry.name == name)?;
        Some(RuleMatch::at(span, fill(entry.message.as_ref(), &self.message, name)))
    }
}

/// The string a `createElement(...)` call gives as its first argument, when the callee is
/// `createElement` or ends in `.createElement`.
fn created_element(call: &SyntaxNode) -> Option<(String, Span)> {
    let [callee, arguments] = call.children.as_slice() else { return None };
    if call.kind != SINGLE || arguments.kind != "arguments" || !(text(callee) == "createElement" || text(callee).ends_with(".createElement")) {
        return None;
    }
    let first = leaves(arguments).into_iter().find(|token| !matches!(leaf_text(token), "(" | ","))?;
    let literal = leaf_text(first);
    (literal.starts_with(['"', '\'']) && first.kind == "StringLiteral").then(|| (unquoted(literal).to_owned(), first.span))
}

impl RuleCheck for RestrictedElementsCheck {
    fn matches(&self, root: &SyntaxNode, unit: &SourceUnit) -> Vec<RuleMatch> {
        let active: Vec<&RestrictedElement> = self.elements.iter().filter(|entry| entry.scope.applies_to(unit.path())).collect();
        if active.is_empty() {
            return Vec::new();
        }
        let tags = visits(root, &|kind| kind == "jsxElementName")
            .into_iter()
            .filter(|visit| !visit.parent().is_some_and(|parent| parent.kind == "jsxClosingElement"))
            .filter_map(|visit| self.reported(&active, &text(visit.node), visit.node.span));
        let calls = visits(root, &|kind| kind == SINGLE)
            .into_iter()
            .filter_map(|visit| created_element(visit.node))
            .filter_map(|(name, span)| self.reported(&active, &name, span));
        tags.chain(calls).collect()
    }
}

/// One property a project forbids: of an object, of any object, or of every object but a few.
#[derive(Debug, Clone)]
pub struct RestrictedProperty {
    object: Option<String>,
    property: Option<String>,
    allow_objects: Vec<String>,
    message: Option<String>,
    scope: PathScope,
}

impl RestrictedProperty {
    /// A forbidden property: `object` and `property` give what it names, at least one of them.
    #[must_use]
    pub const fn new(object: Option<String>, property: Option<String>, allow_objects: Vec<String>, message: Option<String>, scope: PathScope) -> Self {
        Self { object, property, allow_objects, message, scope }
    }

    fn forbids(&self, object: &str, property: &str) -> bool {
        self.object.as_deref().is_none_or(|wanted| wanted == object)
            && self.property.as_deref().is_none_or(|wanted| wanted == property)
            && !(self.object.is_none() && self.allow_objects.iter().any(|allowed| allowed == object))
    }
}

/// Reports a read of a property the project lists, by `object.property`, `object["property"]` or
/// a destructuring `{ property } = object`.
#[derive(Debug, Clone)]
pub struct RestrictedPropertiesCheck {
    properties: Vec<RestrictedProperty>,
    message: String,
}

impl RestrictedPropertiesCheck {
    /// The check of the listed properties.
    #[must_use]
    pub const fn new(properties: Vec<RestrictedProperty>, message: String) -> Self {
        Self { properties, message }
    }

    fn reported(&self, active: &[&RestrictedProperty], object: &str, property: &str, span: Span) -> Option<RuleMatch> {
        let entry = active.iter().find(|entry| entry.forbids(object, property))?;
        Some(RuleMatch::at(span, fill(entry.message.as_ref(), &self.message, &format!("{object}.{property}"))))
    }
}

/// The object, the property and the span of the property of `object.property` and `object["property"]`.
fn member_access(node: &SyntaxNode) -> Option<(String, String, Span)> {
    match node.children.as_slice() {
        [object, dot, name] if node.kind == SINGLE && matches!(leaf_text(dot), "." | "?.") => {
            Some((text(object), text(name), name.span))
        }
        [object, open, key, _] if node.kind == SINGLE && leaf_text(open) == "[" => {
            let literal = leaves(key);
            let [only] = literal.as_slice() else { return None };
            (only.kind == "StringLiteral").then(|| (text(object), unquoted(leaf_text(only)).to_owned(), only.span))
        }
        _ => None,
    }
}

/// The properties a destructuring declaration reads, with the object it reads them from.
fn destructured(declaration: &SyntaxNode) -> Vec<(String, String, Span)> {
    let Some(pattern) = declaration.children.iter().find_map(|part| first_object_literal(part)) else { return Vec::new() };
    let Some(source) = declaration.children.last().filter(|last| last.kind == SINGLE) else { return Vec::new() };
    let object = text(source);
    pattern
        .children
        .iter()
        .filter(|part| part.kind == "propertyAssignment")
        .filter_map(|part| {
            let name = part.children.first()?;
            Some((object.clone(), text(name).trim_matches(['\'', '"']).to_owned(), name.span))
        })
        .collect()
}

impl RuleCheck for RestrictedPropertiesCheck {
    fn matches(&self, root: &SyntaxNode, unit: &SourceUnit) -> Vec<RuleMatch> {
        let active: Vec<&RestrictedProperty> = self.properties.iter().filter(|entry| entry.scope.applies_to(unit.path())).collect();
        if active.is_empty() {
            return Vec::new();
        }
        let members = visits(root, &|kind| kind == SINGLE).into_iter().filter_map(|visit| member_access(visit.node));
        let patterns = visits(root, &|kind| kind == "variableDeclaration").into_iter().flat_map(|visit| destructured(visit.node));
        members
            .chain(patterns)
            .filter_map(|(object, property, span)| self.reported(&active, &object, &property, span))
            .collect()
    }
}

/// The object literal that is the pattern of a declaration, directly or inside `assignable`.
fn first_object_literal(node: &SyntaxNode) -> Option<&SyntaxNode> {
    match node.kind.as_str() {
        "objectLiteral" => Some(node),
        "assignable" => node.children.iter().find(|part| part.kind == "objectLiteral"),
        _ => None,
    }
}
