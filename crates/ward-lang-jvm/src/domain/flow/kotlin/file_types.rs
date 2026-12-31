//! What a Kotlin file says about its names: the imports and package, the types of properties,
//! parameters and function results, the extension functions, and the allow-list collections.

use ward_analysis_engine::domain::regex::Builtin;
use super::super::types::TypeNames;
use super::calls::{created_type, erased_nullability, receiver_of};
use super::asserting::{ASSERTS, Asserting};
use super::syntax::{child, children, has_token, parts, text, token_text};
use std::collections::{HashMap, HashSet};
use std::sync::LazyLock;
use ward_analysis_api::domain::ir::{Span, SyntaxNode};

static ALLOW_LIST: LazyLock<Builtin> =
    LazyLock::new(|| regex(r"^(?:setOf|listOf|persistentSetOf|persistentListOf)(?:<[^()]*>)?\("));
static FACTORY_CALL: LazyLock<Builtin> =
    LazyLock::new(|| regex(r"^([A-Za-z_][\w.]*)\.(\w+)\("));
const FACTORY_RETURNS: [(&str, &str); 4] = [
    ("org.slf4j.LoggerFactory#getLogger", "org.slf4j.Logger"),
    ("java.util.logging.Logger#getLogger", "java.util.logging.Logger"),
    ("org.apache.logging.log4j.LogManager#getLogger", "org.apache.logging.log4j.Logger"),
    ("org.apache.commons.logging.LogFactory#getLog", "org.apache.commons.logging.Log"),
];

fn regex(source: &str) -> Builtin {
    Builtin::new(source)
}

fn compact(written: &str) -> String {
    written.chars().filter(|c| !c.is_whitespace()).collect()
}

/// The imports and package of a Kotlin file.
pub(super) fn type_names(root: &SyntaxNode) -> TypeNames {
    let mut imports = HashMap::new();
    let mut wildcards = Vec::new();
    let mut package = String::new();
    visit_names(root, &mut imports, &mut wildcards, &mut package);
    TypeNames::from_parts(imports, wildcards, package)
}

fn visit_names(
    node: &SyntaxNode,
    imports: &mut HashMap<String, String>,
    wildcards: &mut Vec<String>,
    package: &mut String,
) {
    match node.kind.as_str() {
        "packageHeader" => package.push_str(&identifier_of(node)),
        "importHeader" => add_import(node, imports, wildcards),
        "kotlinFile" | "preamble" | "importList" => node
            .children
            .iter()
            .for_each(|child| visit_names(child, imports, wildcards, package)),
        _ => {}
    }
}

fn add_import(node: &SyntaxNode, imports: &mut HashMap<String, String>, wildcards: &mut Vec<String>) {
    let name = identifier_of(node);
    if name.is_empty() {
        return;
    }
    if has_token(node, "*") {
        wildcards.push(name);
        return;
    }
    let bound = child(node, "importAlias").map_or_else(
        || name.rsplit('.').next().unwrap_or(&name).to_owned(),
        |alias| {
            let written = text(alias);
            written.strip_prefix("as").unwrap_or(&written).to_owned()
        },
    );
    imports.insert(bound, name);
}

fn identifier_of(node: &SyntaxNode) -> String {
    child(node, "identifier").map(text).unwrap_or_default()
}

/// The type a known factory call returns, such as a logger.
pub(super) fn factory_type(expression: &str, types: &TypeNames) -> Option<String> {
    let call = FACTORY_CALL.captures(&compact(expression))?;
    let owner = types.resolve(call.text(1))?;
    let key = format!("{owner}#{}", call.text(2));
    FACTORY_RETURNS
        .iter()
        .find(|(known, _)| *known == key)
        .map(|(_, returned)| (*returned).to_owned())
}

/// The names of a file whose type is the same wherever they are declared.
#[derive(Debug, Clone, Default)]
pub(super) struct FileTypes {
    pub(super) declared: HashMap<String, String>,
    pub(super) constructed: HashMap<String, String>,
    pub(super) returns: HashMap<String, String>,
    /// The extension functions, as `name/arity` with the receiver counted.
    pub(super) extensions: HashSet<String>,
    pub(super) allow_lists: HashSet<String>,
    /// Whether the file declares or imports a `require` or `check` of its own, which asserts
    /// nothing known.
    pub(super) own_asserts: bool,
    /// Whether the file imports all of a package that can declare a `require` or `check`.
    pub(super) foreign_wildcard: bool,
    /// The types with supertypes, whose members can be a `require` or `check`.
    pub(super) inheriting: Vec<Span>,
    /// Where a `require` or `check` of the project may stand in front of the standard one
    /// through an implicit receiver.
    pub(super) receiving: Vec<Span>,
    /// The `try` expressions, whose `catch` or `finally` runs when an assertion fails.
    pub(super) tries: Vec<Span>,
}

struct NameTypes {
    types: HashMap<String, String>,
    lost: HashSet<String>,
}

impl NameTypes {
    fn new() -> Self {
        Self {
            types: HashMap::new(),
            lost: HashSet::new(),
        }
    }

    fn note(&mut self, names: &TypeNames, name: &str, written: Option<String>) {
        let Some(written) = written else {
            self.lost.insert(name.to_owned());
            return;
        };
        let differs = self.types.get(name).is_some_and(|known| {
            *known != written && names.resolve(known) != names.resolve(&written)
        });
        if differs {
            self.lost.insert(name.to_owned());
        } else {
            self.types.insert(name.to_owned(), written);
        }
    }

    fn resolved(mut self) -> HashMap<String, String> {
        self.types.retain(|name, _| !self.lost.contains(name));
        self.types
    }
}

struct Collector<'a> {
    names: &'a TypeNames,
    declared: NameTypes,
    constructed: NameTypes,
    returns: NameTypes,
    extensions: HashSet<String>,
    allow_lists: HashSet<String>,
}

impl FileTypes {
    /// What `tree` says about its names.
    pub(super) fn of(tree: &SyntaxNode, names: &TypeNames, asserting: &Asserting) -> Self {
        let mut collector = Collector {
            names,
            declared: NameTypes::new(),
            constructed: NameTypes::new(),
            returns: NameTypes::new(),
            extensions: HashSet::new(),
            allow_lists: HashSet::new(),
        };
        collector.visit(tree);
        Self {
            declared: collector.declared.resolved(),
            constructed: collector.constructed.resolved(),
            returns: collector.returns.resolved(),
            extensions: collector.extensions,
            allow_lists: collector.allow_lists,
            own_asserts: declares_assert(tree)
                || names.imports_assert(&ASSERTS)
                || asserting.packages.iter().any(|package| names.sees(package)),
            receiving: if asserting.members { spans_of(tree, &has_receiver) } else { Vec::new() },
            foreign_wildcard: names.wildcard_outside(&LIBRARY_PACKAGES),
            inheriting: spans_of(tree, &|node| child(node, "delegationSpecifiers").is_some()),
            tries: spans_of(tree, &|node| node.kind == "tryExpression"),
        }
    }
}

/// The libraries that declare no other `require` or `check` than the standard ones; a wildcard
/// import of any other package may bring one of the project.
const LIBRARY_PACKAGES: [&str; 9] =
    ["java", "javax", "jakarta", "kotlin", "kotlinx", "android", "androidx", "org.springframework", "io.ktor"];
/// The declarations that bind a name which a call of it would reach.
const BINDING: [&str; 4] = ["functionDeclaration", "variableDeclaration", "parameter", "classParameter"];

/// Whether the node gives its body an implicit receiver: a lambda or an extension.
fn has_receiver(node: &SyntaxNode) -> bool {
    node.kind == "functionLiteral" || (node.kind == "functionDeclaration" && node.children.iter().any(|c| c.children.is_empty() && token_text(c) == "."))
}

fn declares_assert(node: &SyntaxNode) -> bool {
    let own = BINDING.contains(&node.kind.as_str())
        && node.children.iter().any(|c| ASSERTS.contains(&text(c).as_str()));
    own || node.children.iter().any(declares_assert)
}

fn spans_of(node: &SyntaxNode, wanted: &dyn Fn(&SyntaxNode) -> bool) -> Vec<Span> {
    let mut found = Vec::new();
    collect_spans(node, wanted, &mut found);
    found
}

fn collect_spans(node: &SyntaxNode, wanted: &dyn Fn(&SyntaxNode) -> bool, found: &mut Vec<Span>) {
    if wanted(node) {
        found.push(node.span);
    }
    node.children.iter().for_each(|child| collect_spans(child, wanted, found));
}

/// The value after the `=` of a `val` without a written type.
fn initializer<'a>(property: &'a SyntaxNode, variable: &SyntaxNode) -> Option<&'a SyntaxNode> {
    if child(variable, "type").is_some() || !has_token(property, "val") {
        return None;
    }
    let inner = parts(property);
    (0..inner.len().saturating_sub(1))
        .find(|index| token_text(inner[*index]) == "=")
        .map(|index| inner[index + 1])
}

fn return_type(function: &SyntaxNode) -> Option<&SyntaxNode> {
    let mut after_colon = false;
    for part in parts(function) {
        if part.children.is_empty() && token_text(part) == ":" {
            after_colon = true;
        } else if after_colon && part.kind == "type" {
            return Some(part);
        }
    }
    None
}

impl Collector<'_> {
    fn visit(&mut self, node: &SyntaxNode) {
        match node.kind.as_str() {
            "propertyDeclaration" => self.property(node),
            "variableDeclaration" => self.variable(node, None, ""),
            "parameter" | "classParameter" => self.parameter(node),
            "functionDeclaration" => self.function(node),
            _ => node.children.iter().for_each(|child| self.visit(child)),
        }
    }

    fn property(&mut self, node: &SyntaxNode) {
        let variable = child(node, "variableDeclaration");
        let created = variable
            .and_then(|v| initializer(node, v))
            .map(created_type)
            .unwrap_or_default();
        let factory = match variable {
            Some(v) if created.is_empty() => initializer(node, v)
                .and_then(|value| factory_type(&text(value), self.names))
                .unwrap_or_default(),
            _ => String::new(),
        };
        if let Some(v) = variable {
            self.allow_list(node, v);
        }
        for part in &node.children {
            if variable.is_some_and(|v| std::ptr::eq(v, part)) {
                let created = (!created.is_empty()).then(|| created.clone());
                self.variable(part, created, &factory);
            } else {
                self.visit(part);
            }
        }
    }

    fn allow_list(&mut self, property: &SyntaxNode, variable: &SyntaxNode) {
        let Some(name) = child(variable, "simpleIdentifier") else {
            return;
        };
        if !has_token(property, "val") {
            return;
        }
        let inner = parts(property);
        let listed = (0..inner.len().saturating_sub(1)).any(|index| {
            token_text(inner[index]) == "=" && ALLOW_LIST.captures(&compact(&text(inner[index + 1]))).is_some()
        });
        if listed {
            self.allow_lists.insert(text(name));
        }
    }

    fn variable(&mut self, node: &SyntaxNode, created: Option<String>, factory: &str) {
        let Some(name) = child(node, "simpleIdentifier") else {
            return;
        };
        let written = text(name);
        if let Some(kind) = child(node, "type") {
            let erased = erased_nullability(&text(kind));
            self.declared.note(self.names, &written, Some(erased));
            return;
        }
        let declared = if created.is_none() && !factory.is_empty() {
            Some(factory.to_owned())
        } else {
            created.clone()
        };
        self.declared.note(self.names, &written, declared);
        if created.is_some() {
            self.constructed.note(self.names, &written, created);
        }
    }

    fn parameter(&mut self, node: &SyntaxNode) {
        if let Some(name) = child(node, "simpleIdentifier") {
            let written = child(node, "type").map(|kind| erased_nullability(&text(kind)));
            self.declared.note(self.names, &text(name), written);
        }
        node.children.iter().for_each(|child| self.visit(child));
    }

    fn function(&mut self, node: &SyntaxNode) {
        if let Some(name) = child(node, "identifier") {
            let written = text(name);
            if receiver_of(node).is_some() {
                let arity = child(node, "functionValueParameters")
                    .map_or(0, |list| children(list, "functionValueParameter").len());
                self.extensions.insert(format!("{written}/{}", arity + 1));
            }
            let returned = return_type(node).map(|kind| erased_nullability(&text(kind)));
            self.returns.note(self.names, &written, returned);
        }
        node.children.iter().for_each(|child| self.visit(child));
    }
}
