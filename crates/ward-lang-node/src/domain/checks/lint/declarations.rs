//! The checks of declarations: enum members, merged classes and interfaces, misused constructors,
//! namespaces, aliases of `this` and explicit `any`.

use super::decimal::canonical_decimal;
use super::text::{INFIX_PARTS, children_of, has_token, is_token, is_within, nodes_of, text_of};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::LazyLock;
use ward_analysis_api::domain::ir::{SourceUnit, Span, SyntaxNode};
use ward_analysis_engine::domain::check::RuleCheck;
use ward_analysis_engine::domain::regex::Builtin;
use ward_analysis_engine::domain::rule::RuleMatch;

const EXPRESSION: &str = "singleExpression";
const CLASS_DECLARATION: &str = "classDeclaration";
const INTERFACE_DECLARATION: &str = "interfaceDeclaration";
const NUMBER: &str = "number:";
const STRING: &str = "string:";

/// The node after the token `keyword` among the children of `declaration`.
fn after_keyword<'a>(declaration: &'a SyntaxNode, keyword: &str) -> Option<&'a SyntaxNode> {
    declaration
        .children
        .windows(2)
        .find(|pair| is_token(Some(&pair[0]), keyword))
        .map(|pair| &pair[1])
}

/// Reports an enum member whose literal value an earlier member of the same enum already has.
#[derive(Debug, Clone)]
pub struct DuplicateEnumValuesCheck {
    message: String,
}

impl DuplicateEnumValuesCheck {
    /// The check with the message of the rule; `{value}` is the repeated value.
    #[must_use]
    pub const fn new(message: String) -> Self {
        Self { message }
    }

    fn check_body(&self, body: &SyntaxNode, out: &mut Vec<RuleMatch>) {
        let mut seen = BTreeSet::new();
        for member in nodes_of(body, "enumMember") {
            let Some(value) = initializer_of(member).and_then(value_of) else {
                continue;
            };
            if !seen.insert(value.clone()) {
                let message = self.message.replace("{value}", display(&value));
                out.push(RuleMatch::at(member.span, message));
            }
        }
    }
}

fn initializer_of(member: &SyntaxNode) -> Option<&SyntaxNode> {
    let parts = &member.children;
    (parts.len() == INFIX_PARTS && parts[2].kind == EXPRESSION).then(|| &parts[2])
}

/// The canonical value of a static initializer, or none when it is not static.
fn value_of(init: &SyntaxNode) -> Option<String> {
    let text = text_of(init);
    if let Some(inner) = quoted(&text) {
        return Some(format!("{STRING}{inner}"));
    }
    number_of(init, &text)
}

/// The text inside the quotes of a string literal.
fn quoted(text: &str) -> Option<&str> {
    let first = text.chars().next().filter(|c| *c == '\'' || *c == '"')?;
    let inner = text.strip_prefix(first)?.strip_suffix(first)?;
    Some(inner)
}

fn number_of(init: &SyntaxNode, text: &str) -> Option<String> {
    let parts = &init.children;
    if parts.len() == 2 && is_sign(&parts[0]) {
        let operand = &parts[1];
        let inner = number_of(operand, &text_of(operand))?;
        let minus = if is_token(Some(&parts[0]), "-") {
            "-"
        } else {
            ""
        };
        return Some(format!("{NUMBER}{minus}{}", &inner[NUMBER.len()..]));
    }
    canonical_decimal(&text.replace('_', "")).map(|value| format!("{NUMBER}{value}"))
}

fn is_sign(node: &SyntaxNode) -> bool {
    is_token(Some(node), "-") || is_token(Some(node), "+")
}

fn display(value: &str) -> &str {
    value
        .strip_prefix(NUMBER)
        .or_else(|| value.strip_prefix(STRING))
        .unwrap_or(value)
}

impl RuleCheck for DuplicateEnumValuesCheck {
    fn matches(&self, root: &SyntaxNode, _unit: &SourceUnit) -> Vec<RuleMatch> {
        let mut out = Vec::new();
        for body in nodes_of(root, "enumBody") {
            self.check_body(body, &mut out);
        }
        out
    }
}

const SCOPES: [&str; 5] = [
    "program",
    "block",
    "functionBody",
    "namespaceDeclaration",
    "classTail",
];

/// Reports a class and an interface that share a name in one scope, which merge unsafely.
#[derive(Debug, Clone)]
pub struct DeclarationMergingCheck {
    message: String,
}

impl DeclarationMergingCheck {
    /// The check with the message of the rule.
    #[must_use]
    pub const fn new(message: String) -> Self {
        Self { message }
    }

    fn scan(&self, scope: &SyntaxNode, out: &mut Vec<RuleMatch>) {
        let mut names = Vec::new();
        let mut kinds: BTreeMap<String, BTreeSet<&str>> = BTreeMap::new();
        collect_declarations(scope, scope, &mut names, &mut kinds);
        for name in names {
            if kinds
                .get(&text_of(name))
                .is_some_and(|both| both.len() == 2)
            {
                out.push(RuleMatch::at(name.span, self.message.clone()));
            }
        }
    }
}

fn collect_declarations<'a>(
    scope: &SyntaxNode,
    node: &'a SyntaxNode,
    names: &mut Vec<&'a SyntaxNode>,
    kinds: &mut BTreeMap<String, BTreeSet<&'static str>>,
) {
    if !std::ptr::eq(node, scope) && SCOPES.contains(&node.kind.as_str()) {
        return;
    }
    let keyword = match node.kind.as_str() {
        CLASS_DECLARATION => Some("class"),
        INTERFACE_DECLARATION => Some("interface"),
        _ => None,
    };
    if let Some((keyword, name)) = keyword.and_then(|k| after_keyword(node, k).map(|n| (k, n))) {
        names.push(name);
        kinds.entry(text_of(name)).or_default().insert(keyword);
    }
    for child in &node.children {
        collect_declarations(scope, child, names, kinds);
    }
}

impl RuleCheck for DeclarationMergingCheck {
    fn matches(&self, root: &SyntaxNode, _unit: &SourceUnit) -> Vec<RuleMatch> {
        let mut out = Vec::new();
        self.scan(root, &mut out);
        for kind in SCOPES {
            for scope in nodes_of(root, kind) {
                if !std::ptr::eq(scope, root) {
                    self.scan(scope, &mut out);
                }
            }
        }
        out
    }
}

/// Reports a `new` method in a class, or a constructor in an interface, that builds the type.
#[derive(Debug, Clone)]
pub struct MisusedNewCheck {
    class_message: String,
    interface_message: String,
}

impl MisusedNewCheck {
    /// The check with the messages for a class and for an interface.
    #[must_use]
    pub const fn new(class_message: String, interface_message: String) -> Self {
        Self {
            class_message,
            interface_message,
        }
    }

    fn check_class(&self, declaration: &SyntaxNode, out: &mut Vec<RuleMatch>) {
        let name = after_keyword(declaration, "class").map(text_of);
        for member in nodes_of(declaration, "propertyMemberDeclaration") {
            let signatures = children_of(member, "callSignature");
            if named(member, "new")
                && !has_token(member, "{")
                && signatures.len() == 1
                && returns(signatures[0], name.as_deref())
            {
                out.push(RuleMatch::at(member.span, self.class_message.clone()));
            }
        }
    }

    fn check_interface(&self, declaration: &SyntaxNode, out: &mut Vec<RuleMatch>) {
        let name = after_keyword(declaration, "interface").map(text_of);
        let constructs = nodes_of(declaration, "constructSignature")
            .into_iter()
            .filter(|signature| returns(signature, name.as_deref()));
        let constructors = nodes_of(declaration, "methodSignature")
            .into_iter()
            .filter(|signature| named(signature, "constructor"));
        for signature in constructs.chain(constructors) {
            out.push(RuleMatch::at(
                signature.span,
                self.interface_message.clone(),
            ));
        }
    }
}

fn named(node: &SyntaxNode, name: &str) -> bool {
    children_of(node, "propertyName")
        .into_iter()
        .any(|property| text_of(property) == name)
}

fn returns(signature: &SyntaxNode, name: Option<&str>) -> bool {
    let annotations = children_of(signature, "typeAnnotation");
    name.is_some_and(|name| annotations.len() == 1 && text_of(annotations[0]) == format!(":{name}"))
}

impl RuleCheck for MisusedNewCheck {
    fn matches(&self, root: &SyntaxNode, _unit: &SourceUnit) -> Vec<RuleMatch> {
        let mut out = Vec::new();
        for declaration in nodes_of(root, CLASS_DECLARATION) {
            self.check_class(declaration, &mut out);
        }
        for declaration in nodes_of(root, INTERFACE_DECLARATION) {
            self.check_interface(declaration, &mut out);
        }
        out
    }
}

const NAMESPACE: &str = "namespaceDeclaration";
const STATEMENT: &str = "statement";
const JSX_NAMESPACE: &str = "JSX";
const TYPE_DECLARATIONS: [&str; 2] = ["interfaceDeclaration", "typeAliasDeclaration"];
/// The declarations that a namespace of types merges with, and the keyword before their name.
const MERGEABLE: [(&str, &str); 4] = [
    ("interfaceDeclaration", "interface"),
    ("typeAliasDeclaration", "type"),
    ("classDeclaration", "class"),
    ("functionDeclaration", "function"),
];

static GLOBAL: LazyLock<Builtin> =
    LazyLock::new(|| Builtin::new("^(declare)?global\\b"));
static AMBIENT_MODULE: LazyLock<Builtin> =
    LazyLock::new(|| Builtin::new("^(declare)?module[\"']"));
static DEFINITION_FILE: LazyLock<Builtin> = LazyLock::new(|| {
    Builtin::new("\\.d\\.([cm]?ts|.*\\.ts)$")
});

/// Reports the TypeScript namespaces of typescript-eslint's `no-namespace`. A global augmentation
/// (`declare global`), the namespaces in it and an ambient module (`declare module "x"`) are never reported. Definition
/// files are allowed unless `allow_definition_files` is false, and a `declare` namespace (with its
/// contents) is allowed when `allow_declarations` is set.
#[derive(Debug, Clone)]
pub struct NoNamespaceCheck {
    allow_declarations: bool,
    allow_definition_files: bool,
    message: String,
}

impl NoNamespaceCheck {
    /// The check with its two options and the message of each finding.
    #[must_use]
    pub const fn new(
        allow_declarations: bool,
        allow_definition_files: bool,
        message: String,
    ) -> Self {
        Self {
            allow_declarations,
            allow_definition_files,
            message,
        }
    }
}

/// The text of a node without its white space, so that the token joins read the same either way.
fn without_spaces(node: &SyntaxNode) -> String {
    text_of(node)
        .chars()
        .filter(|c| !c.is_whitespace())
        .collect()
}

/// Whether a declaration is a namespace, not a global augmentation or ambient module.
fn reportable(node: &SyntaxNode) -> bool {
    let head = without_spaces(node);
    !GLOBAL.is_match(&head) && !AMBIENT_MODULE.is_match(&head)
}

/// The spans of the namespace declarations that start with `declare`.
fn declared_spans(root: &SyntaxNode) -> Vec<Span> {
    nodes_of(root, NAMESPACE)
        .into_iter()
        .filter(|node| without_spaces(node).starts_with("declare"))
        .map(|node| node.span)
        .collect()
}

/// The spans of the `declare global` augmentations.
fn global_augmentation_spans(root: &SyntaxNode) -> Vec<Span> {
    nodes_of(root, NAMESPACE)
        .into_iter()
        .filter(|node| GLOBAL.is_match(&without_spaces(node)))
        .map(|node| node.span)
        .collect()
}

/// The name that the namespace declares, after `namespace` or `module`.
fn namespace_name(node: &SyntaxNode) -> Option<String> {
    after_keyword(node, "namespace")
        .or_else(|| after_keyword(node, "module"))
        .map(text_of)
}

/// The declaration that a statement holds, through the statements that wrap it after `export`.
fn declaration_of(statement: &SyntaxNode) -> Option<&SyntaxNode> {
    let last = statement.children.last()?;
    if last.kind == STATEMENT {
        declaration_of(last)
    } else {
        Some(last)
    }
}

/// Whether the statement is `export {};`, which declares nothing.
fn is_empty_export(node: &SyntaxNode) -> bool {
    node.kind == "exportStatement" && without_spaces(node) == "export{};"
}

/// Whether the namespace holds only interfaces, type aliases and namespaces of the same kind, so
/// that it has no value and is no module in disguise.
fn declares_only_types(namespace: &SyntaxNode) -> bool {
    children_of(namespace, "statementList")
        .into_iter()
        .flat_map(|list| list.children.iter())
        .filter(|statement| statement.kind == STATEMENT)
        .all(|statement| match declaration_of(statement) {
            Some(inner) if inner.kind == NAMESPACE => declares_only_types(inner),
            Some(inner) => {
                TYPE_DECLARATIONS.contains(&inner.kind.as_str()) || is_empty_export(inner)
            }
            None => false,
        })
}

/// Whether the file declares a type, class or function called `name` besides `namespace`.
fn merges_with(root: &SyntaxNode, namespace: &SyntaxNode, name: &str) -> bool {
    MERGEABLE.iter().any(|(kind, keyword)| {
        nodes_of(root, kind).into_iter().any(|other| {
            other.span != namespace.span
                && after_keyword(other, keyword).is_some_and(|found| text_of(found) == name)
        })
    })
}

/// A namespace of types that cannot be an ES module: it merges with a type, class or function of
/// its name, or it is the `JSX` namespace that the compiler reads the element types from.
fn is_type_namespace(root: &SyntaxNode, namespace: &SyntaxNode) -> bool {
    declares_only_types(namespace)
        && namespace_name(namespace)
            .is_some_and(|name| name == JSX_NAMESPACE || merges_with(root, namespace, &name))
}

fn type_namespace_spans(root: &SyntaxNode) -> Vec<Span> {
    nodes_of(root, NAMESPACE)
        .into_iter()
        .filter(|node| is_type_namespace(root, node))
        .map(|node| node.span)
        .collect()
}

impl RuleCheck for NoNamespaceCheck {
    fn matches(&self, root: &SyntaxNode, unit: &SourceUnit) -> Vec<RuleMatch> {
        if self.allow_definition_files && DEFINITION_FILE.is_match(&unit.path().to_lowercase()) {
            return Vec::new();
        }
        let mut declared = type_namespace_spans(root);
        // A global augmentation has no ES-module spelling, so neither have the namespaces it adds to.
        declared.extend(global_augmentation_spans(root));
        if self.allow_declarations {
            declared.extend(declared_spans(root));
        }
        nodes_of(root, NAMESPACE)
            .into_iter()
            .filter(|node| reportable(node) && !is_within(&node.span, &declared))
            .map(|node| RuleMatch::at(node.span, self.message.clone()))
            .collect()
    }
}

/// Reports a variable or assignment that stores `this` under another name.
#[derive(Debug, Clone)]
pub struct ThisAliasCheck {
    allow_destructuring: bool,
    allowed_names: BTreeSet<String>,
    message: String,
}

impl ThisAliasCheck {
    /// The check with the rule's options and message.
    #[must_use]
    pub const fn new(
        allow_destructuring: bool,
        allowed_names: BTreeSet<String>,
        message: String,
    ) -> Self {
        Self {
            allow_destructuring,
            allowed_names,
            message,
        }
    }

    fn is_reported(&self, node: &SyntaxNode) -> bool {
        let parts = &node.children;
        if parts.len() != INFIX_PARTS
            || !is_token(parts.get(1), "=")
            || text_of(&parts[2]) != "this"
        {
            return false;
        }
        let name = text_of(&parts[0]);
        if is_identifier(&name) {
            !self.allowed_names.contains(&name)
        } else {
            !self.allow_destructuring
        }
    }
}

/// Whether `name` is a plain ASCII identifier.
fn is_identifier(name: &str) -> bool {
    let mut chars = name.chars();
    chars
        .next()
        .is_some_and(|c| c.is_ascii_alphabetic() || c == '_' || c == '$')
        && chars.all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '$')
}

impl RuleCheck for ThisAliasCheck {
    fn matches(&self, root: &SyntaxNode, _unit: &SourceUnit) -> Vec<RuleMatch> {
        nodes_of(root, "variableDeclaration")
            .into_iter()
            .chain(nodes_of(root, EXPRESSION))
            .filter(|node| self.is_reported(node))
            .map(|node| RuleMatch::at(node.span, self.message.clone()))
            .collect()
    }
}

static ARRAY: LazyLock<Builtin> =
    LazyLock::new(|| Builtin::new("(Readonly)?Array<.*>"));

/// Reports the `any` keyword of a type, but not in a rest parameter array when allowed.
#[derive(Debug, Clone)]
pub struct NoExplicitAnyCheck {
    ignore_rest_args: bool,
    message: String,
}

impl NoExplicitAnyCheck {
    /// The check with the rule's option and message.
    #[must_use]
    pub const fn new(ignore_rest_args: bool, message: String) -> Self {
        Self {
            ignore_rest_args,
            message,
        }
    }
}

/// The spans of the array type annotations of the rest parameters.
fn rest_annotations(root: &SyntaxNode) -> Vec<Span> {
    nodes_of(root, "restParameter")
        .into_iter()
        .flat_map(|rest| children_of(rest, "typeAnnotation"))
        .filter(|annotation| is_array_annotation(annotation))
        .map(|annotation| annotation.span)
        .collect()
}

/// Whether a type annotation is an array type, `T[]` or `Array<T>`.
fn is_array_annotation(annotation: &SyntaxNode) -> bool {
    let text = text_of(annotation);
    let ty = text.strip_prefix(':').map_or(text.as_str(), |rest| {
        rest.trim_start_matches(char::is_whitespace)
    });
    ty.ends_with("[]") || ARRAY.is_whole_match(ty)
}

impl RuleCheck for NoExplicitAnyCheck {
    fn matches(&self, root: &SyntaxNode, _unit: &SourceUnit) -> Vec<RuleMatch> {
        let allowed = if self.ignore_rest_args {
            rest_annotations(root)
        } else {
            Vec::new()
        };
        nodes_of(root, "predefinedType")
            .into_iter()
            .filter(|node| text_of(node) == "any" && !is_within(&node.span, &allowed))
            .map(|node| RuleMatch::at(node.span, self.message.clone()))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_identifier_is_plain_ascii() {
        assert!(is_identifier("self_1$"));
        assert!(!is_identifier("1a"));
        assert!(!is_identifier("{ a }"));
        assert!(!is_identifier(""));
    }

    #[test]
    fn a_quoted_text_gives_its_inside() {
        assert_eq!(quoted("'a'"), Some("a"));
        assert_eq!(quoted("\"\""), Some(""));
        assert_eq!(quoted("'"), None);
        assert_eq!(quoted("'a\""), None);
    }
}
