//! The summary of a Swift file for the whole-project rules, as `SwiftFileSummarizer` (with
//! `SwiftMemberDeclarations` and `SwiftUseScan`) writes it: imported modules and spelled names,
//! declared types, plain functions and stored properties, public declarations, and the names the
//! file reads and assigns. A name read in an inheritance clause counts as `conformance:<name>`.
mod interface;

use crate::domain::layout::{MANIFEST, library_directories};
use crate::domain::checks::trees::{Utf8Offsets, compact, descendants, text_of};
use crate::domain::scopes::expressions::{assignment, interpolated_operators, interpolated_words, plain_name};
use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::sync::LazyLock;
use ward_analysis_api::domain::ir::{FileSummary, Reference, SourceUnit, Span, Symbol, SyntaxNode};
use ward_analysis_api::domain::port::FileSummarizer;
use ward_analysis_engine::domain::regex::JavaRegex;

/// The specifier prefix of an import, so the resolver can tell modules from other references.
pub const MODULE_PREFIX: &str = "module:";
/// The specifier prefix of a name use, which the resolver matches against declared types.
pub const NAME_PREFIX: &str = "name:";
/// The prefix of a name read in an inheritance clause.
pub const CONFORMANCE_PREFIX: &str = "conformance:";
/// The prefix of the kind of a public declaration.
pub const PUBLIC_KIND_PREFIX: &str = "public:";

const IDENTIFIER: &str = "Identifier";
const TYPE_DECLARATIONS: [&str; 5] = ["class_declaration", "struct_declaration", "enum_declaration", "protocol_declaration", "typealias_declaration"];
const TYPE_NAMES: [&str; 5] = ["class_name", "struct_name", "enum_name", "protocol_name", "typealias_name"];
const TYPE_KINDS: [&str; 6] = ["class_declaration", "struct_declaration", "enum_declaration", "protocol_declaration", "extension_declaration", "actor_declaration"];
const BLOCK_KINDS: [&str; 6] = ["function_declaration", "code_block", "closure_expression", "initializer_declaration", "deinitializer_declaration", "subscript_declaration"];
const OPEN_BODIES: [&str; 3] = ["protocol_declaration", "extension_declaration", "actor_declaration"];

static PUBLIC_HEADER: LazyLock<Option<JavaRegex>> = LazyLock::new(|| JavaRegex::new(r"(^|\s)(public|open)\s").ok());
static PLAIN_FUNCTION_HEADER: LazyLock<Option<JavaRegex>> =
    LazyLock::new(|| JavaRegex::new(r"\s*((private|fileprivate|internal|static|final|mutating|nonmutating)\s+)*func\s*").ok());
static PLAIN_VARIABLE_HEADER: LazyLock<Option<JavaRegex>> = LazyLock::new(|| JavaRegex::new(r"\s*((private|fileprivate|internal|static|final)\s+)*var\s*").ok());
static PLAIN_PROTOCOL_HEADER: LazyLock<Option<JavaRegex>> = LazyLock::new(|| JavaRegex::new(r"\s*((private|fileprivate|internal)\s+)?protocol\s*").ok());

fn finds(pattern: Option<&JavaRegex>, text: &str) -> bool {
    pattern.is_some_and(|pattern| pattern.is_match(text))
}

fn whole(pattern: Option<&JavaRegex>, text: &str) -> bool {
    pattern.is_some_and(|pattern| pattern.is_whole_match(text))
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Context {
    File,
    Member,
    Local,
    Blocked,
}

#[derive(Default)]
struct Collected {
    imports: Vec<Reference>,
    types: Vec<Symbol>,
    functions: Vec<Symbol>,
    properties: Vec<Symbol>,
    publics: Vec<Symbol>,
    protocol_names: HashSet<Span>,
    declared_names: HashSet<Span>,
    fixed_names: BTreeSet<String>,
    /// The names of functions that the language calls without naming them.
    implicit_calls: HashSet<Span>,
}

fn symbol(name: String, span: Span, kind: &str) -> Symbol {
    Symbol { name, span, kind: kind.to_owned(), detail: String::new() }
}

fn reference(specifier: String, span: Span) -> Reference {
    Reference { specifier, span, deferred: false }
}

/// The summarizer of Swift files.
pub struct SwiftFileSummarizer;

impl FileSummarizer for SwiftFileSummarizer {
    fn summarize(&self, unit: &SourceUnit, tree: &SyntaxNode) -> FileSummary {
        let mut found = Collected::default();
        let source = Source { text: unit.text(), offsets: Utf8Offsets::of(unit.text()) };
        collect(tree, "", Context::File, &source, &mut found);
        let own: HashSet<String> = found.types.iter().map(|t| last_component(&t.name).to_owned()).collect();
        let mut names = BTreeMap::new();
        let mut order = Vec::new();
        collect_names(tree, &own, &mut names, &mut order);
        let mut imports = std::mem::take(&mut found.imports);
        imports.extend(order.into_iter().map(|name| {
            let span = names[&name];
            reference(format!("{NAME_PREFIX}{name}"), span)
        }));
        let mut exports = found.types.clone();
        exports.extend(found.publics.iter().cloned());
        let mut declared: Vec<Symbol> = found
            .types
            .iter()
            .map(|t| if found.protocol_names.contains(&t.span) { symbol(t.name.clone(), t.span, "protocol") } else { t.clone() })
            .collect();
        declared.extend(found.functions.iter().cloned());
        declared.extend(found.properties.iter().cloned());
        let mut excluded = found.declared_names.clone();
        let mut assigned = BTreeSet::new();
        collect_assignments(tree, &mut excluded, &mut assigned);
        let mut used = found.fixed_names.clone();
        collect_uses(tree, &excluded, &mut used, false);
        used.extend(interface::facts(tree));
        if unit.path() == MANIFEST {
            used.extend(library_directories(unit.text()).into_iter().map(|directory| format!("library:{directory}")));
        }
        let mut summary = FileSummary::declarations(unit.path(), exports, imports, declared);
        summary.used_names = used;
        summary.assigned_names = assigned;
        summary
    }
}

/// The last dot-separated part of a qualified name: the name a use of the type writes.
#[must_use]
pub fn last_component(qualified: &str) -> &str {
    qualified.rsplit('.').next().unwrap_or(qualified)
}

/// The text of a file with the byte offsets of its UTF-16 offsets.
struct Source<'a> {
    text: &'a str,
    offsets: Utf8Offsets,
}

impl Source<'_> {
    fn slice(&self, start: usize, end: usize) -> String {
        if start > end || end > self.offsets.units() {
            return String::new();
        }
        self.text[self.offsets.byte(start)..self.offsets.byte(end)].to_owned()
    }
}

/// The source text from the start of `node` to its name.
fn header(node: &SyntaxNode, name: &SyntaxNode, source: &Source<'_>) -> String {
    source.slice(node.span.start_offset(), name.span.start_offset())
}

fn collect_names(node: &SyntaxNode, own: &HashSet<String>, names: &mut BTreeMap<String, Span>, order: &mut Vec<String>) {
    if node.kind == "import_declaration" {
        return;
    }
    if node.kind == IDENTIFIER
        && let Some(name) = node.fields.get("text")
        && !own.contains(name)
        && !names.contains_key(name)
    {
        names.insert(name.clone(), node.span);
        order.push(name.clone());
    }
    node.children.iter().for_each(|child| collect_names(child, own, names, order));
}

fn collect(node: &SyntaxNode, scope: &str, context: Context, source: &Source<'_>, found: &mut Collected) {
    if node.kind == "import_declaration" {
        found.imports.extend(import_of(node));
        return;
    }
    let inner = declare(node, scope, source, found);
    match node.kind.as_str() {
        "protocol_declaration" => declare_protocol(node, source, found),
        "function_declaration" => declare_function(node, context, source, found),
        "variable_declaration" if context == Context::Member => declare_property(node, source, found),
        _ => {}
    }
    let inner_context = child_context(node, context);
    node.children.iter().for_each(|child| collect(child, &inner, inner_context, source, found));
}

fn declare(node: &SyntaxNode, scope: &str, source: &Source<'_>, found: &mut Collected) -> String {
    if !TYPE_DECLARATIONS.contains(&node.kind.as_str()) {
        return scope.to_owned();
    }
    let Some(name) = name_of(node) else {
        return scope.to_owned();
    };
    let qualified = if scope.is_empty() { text_of(name) } else { format!("{scope}.{}", text_of(name)) };
    found.types.push(symbol(qualified.clone(), name.span, ""));
    implicit_calls(node, &mut found.implicit_calls);
    if finds(PUBLIC_HEADER.as_ref(), &header(node, name, source)) {
        found.publics.push(symbol(qualified.clone(), name.span, "public:type"));
    }
    qualified
}

const RESULT_BUILDER_METHODS: [&str; 8] = [
    "buildArray",
    "buildBlock",
    "buildEither",
    "buildExpression",
    "buildFinalResult",
    "buildLimitedAvailability",
    "buildOptional",
    "buildPartialBlock",
];

/// Adds the functions of a `@resultBuilder` or `@dynamicCallable` type that the compiler calls.
fn implicit_calls(declaration: &SyntaxNode, found: &mut HashSet<Span>) {
    let attributes: Vec<String> = declaration
        .children
        .iter()
        .filter(|c| c.kind == "attributes")
        .flat_map(|c| descendants(c, "attribute_name"))
        .map(|name| last_component(&text_of(name)).to_owned())
        .collect();
    let has = |wanted: &str| attributes.iter().any(|attribute| attribute == wanted);
    let builder = has("resultBuilder");
    let callable = has("dynamicCallable");
    if !builder && !callable {
        return;
    }
    for function in members(declaration) {
        let Some(name) = function.children.iter().find(|c| c.kind == "function_name") else {
            continue;
        };
        let text = text_of(name);
        if (builder && RESULT_BUILDER_METHODS.contains(&text.as_str())) || (callable && text == "dynamicallyCall") {
            found.insert(name.span);
        }
    }
}

/// The functions declared by a type itself, not those of a type or function inside it.
fn members(node: &SyntaxNode) -> Vec<&SyntaxNode> {
    let mut out = Vec::new();
    for child in &node.children {
        if child.kind == "function_declaration" {
            out.push(child);
        } else if !TYPE_KINDS.contains(&child.kind.as_str()) {
            out.extend(members(child));
        }
    }
    out
}

fn declare_protocol(node: &SyntaxNode, source: &Source<'_>, found: &mut Collected) {
    let Some(name) = name_of(node) else {
        return;
    };
    found.declared_names.insert(name.span);
    if whole(PLAIN_PROTOCOL_HEADER.as_ref(), &header(node, name, source)) {
        found.protocol_names.insert(name.span);
    }
}

fn name_of(declaration: &SyntaxNode) -> Option<&SyntaxNode> {
    for child in &declaration.children {
        if TYPE_NAMES.contains(&child.kind.as_str()) {
            return Some(child);
        }
        if !child.kind.ends_with("_body")
            && let Some(nested) = name_of(child)
        {
            return Some(nested);
        }
    }
    None
}

fn import_of(declaration: &SyntaxNode) -> Option<Reference> {
    let path = declaration.children.iter().find(|c| c.kind == "import_path")?;
    let module = path.children.iter().find(|c| c.kind == "import_path_identifier")?;
    Some(reference(format!("{MODULE_PREFIX}{}", text_of(module)), declaration.span))
}

fn child_context(node: &SyntaxNode, context: Context) -> Context {
    if context == Context::Blocked {
        return Context::Blocked;
    }
    if TYPE_KINDS.contains(&node.kind.as_str()) {
        return if opens_body(node) || context == Context::Local { Context::Blocked } else { Context::Member };
    }
    if BLOCK_KINDS.contains(&node.kind.as_str()) {
        return Context::Local;
    }
    context
}

fn opens_body(node: &SyntaxNode) -> bool {
    OPEN_BODIES.contains(&node.kind.as_str())
        || (TYPE_DECLARATIONS.contains(&node.kind.as_str()) && node.children.iter().any(|c| c.kind == "type_inheritance_clause"))
}

fn declare_function(node: &SyntaxNode, context: Context, source: &Source<'_>, found: &mut Collected) {
    let Some(name) = node.children.iter().find(|c| c.kind == "function_name") else {
        return;
    };
    found.declared_names.insert(name.span);
    let header = header(node, name, source);
    if context != Context::Local {
        add_public(node, name, source, "public:function", found);
    }
    // `value()` calls `callAsFunction` without naming it
    if found.implicit_calls.contains(&name.span) || (context == Context::Member && text_of(name) == "callAsFunction") {
        return;
    }
    if context != Context::Blocked && whole(PLAIN_FUNCTION_HEADER.as_ref(), &header) {
        found.functions.push(symbol(text_of(name), name.span, "function"));
    } else {
        found.fixed_names.insert(text_of(name));
    }
}

fn declare_property(node: &SyntaxNode, source: &Source<'_>, found: &mut Collected) {
    let Some(name) = node.children.iter().find(|c| c.kind == "variable_name").or_else(|| simple_pattern_name(node)) else {
        typed_public_property(node, source, found);
        return;
    };
    found.declared_names.insert(name.span);
    add_public(node, name, source, "public:property", found);
    let rest = source.slice(name.span.start_offset(), node.span.end_offset());
    if whole(PLAIN_VARIABLE_HEADER.as_ref(), &header(node, name, source)) && !rest.contains('{') {
        found.properties.push(symbol(text_of(name), name.span, "property"));
    }
}

fn initializers(declaration: &SyntaxNode) -> Vec<&SyntaxNode> {
    declaration
        .children
        .iter()
        .find(|c| c.kind == "pattern_initializer_list")
        .map(|list| list.children.iter().filter(|c| c.kind == "pattern_initializer").collect())
        .unwrap_or_default()
}

fn typed_public_property(node: &SyntaxNode, source: &Source<'_>, found: &mut Collected) {
    let pattern = initializers(node).first().and_then(|initializer| initializer.children.iter().find(|c| c.kind == "pattern"));
    if let Some(name) = pattern.and_then(|pattern| first_identifier(pattern)) {
        found.declared_names.insert(name.span);
        add_public(node, name, source, "public:property", found);
    }
}

fn add_public(node: &SyntaxNode, name: &SyntaxNode, source: &Source<'_>, kind: &str, found: &mut Collected) {
    if finds(PUBLIC_HEADER.as_ref(), &header(node, name, source)) {
        found.publics.push(symbol(text_of(name), name.span, kind));
    }
}

fn simple_pattern_name(declaration: &SyntaxNode) -> Option<&SyntaxNode> {
    let [initializer] = initializers(declaration)[..] else {
        return None;
    };
    let pattern = initializer.children.iter().find(|c| c.kind == "pattern")?;
    first_identifier(pattern).filter(|identifier| text_of(identifier) == text_of(pattern))
}

fn first_identifier(node: &SyntaxNode) -> Option<&SyntaxNode> {
    if node.kind == IDENTIFIER {
        return Some(node);
    }
    node.children.iter().find_map(first_identifier)
}

fn collect_assignments(node: &SyntaxNode, excluded: &mut HashSet<Span>, assigned: &mut BTreeSet<String>) {
    if node.kind == "import_declaration" {
        return;
    }
    if node.kind == "expression"
        && let Some(target) = assigned_target(node)
    {
        excluded.insert(target.span);
        assigned.insert(text_of(target));
    }
    node.children.iter().for_each(|child| collect_assignments(child, excluded, assigned));
}

fn assigned_target(expression: &SyntaxNode) -> Option<&SyntaxNode> {
    let target = expression.children.iter().find(|c| c.kind == "prefix_expression")?;
    let operators = expression.children.iter().find(|c| c.kind == "binary_expressions")?;
    (assignment(operators) == "=").then(|| plain_name(target)).flatten()
}

/// The operators that using `operator` also calls: `!=` is made from `==`, and the other
/// comparisons from `<`.
fn implied_operator(operator: &str) -> Option<&'static str> {
    match operator {
        "!=" => Some("=="),
        ">" | "<=" | ">=" => Some("<"),
        _ => None,
    }
}

fn collect_uses(node: &SyntaxNode, excluded: &HashSet<Span>, used: &mut BTreeSet<String>, conformance: bool) {
    // the operator that a declaration names is no use of it
    if matches!(node.kind.as_str(), "import_declaration" | "operator_declaration") {
        return;
    }
    if node.kind == "operator_" {
        let operator = compact(node);
        used.extend(implied_operator(&operator).map(str::to_owned));
        used.insert(operator);
    }
    // a `case` pattern may match through `~=`
    if node.kind == "switch_case" {
        used.insert("~=".to_owned());
    }
    if node.kind == "string_literal" {
        let literal = text_of(node);
        used.extend(interpolated_words(&literal));
        for operator in interpolated_operators(&literal) {
            used.extend(implied_operator(&operator).map(str::to_owned));
            used.insert(operator);
        }
    }
    if node.kind == IDENTIFIER
        && let Some(name) = node.fields.get("text")
        && !excluded.contains(&node.span)
    {
        used.insert(if conformance { format!("{CONFORMANCE_PREFIX}{name}") } else { name.clone() });
    }
    let in_clause = conformance || node.kind == "type_inheritance_clause";
    let declared = node.kind == "function_name";
    node.children
        .iter()
        .filter(|child| !(declared && child.kind == "operator_"))
        .for_each(|child| collect_uses(child, excluded, used, in_clause));
}
