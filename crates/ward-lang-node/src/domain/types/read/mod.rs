//! What a file declares, as 0.12.x `DeclReader`, `ExportReader`, `NamespaceReader`,
//! `ValueDeclReader` and `TypeDeclReader` read it from the syntax tree.

mod members;
pub mod sigs;

use super::model::{Decl, DeclKind, Export, FileDecls, Header, Import, TsType};
use super::outline::{is_never_untyped, outline};
use super::parse::parse;
use super::tree::{child, children, find, find_all, has_token, leaves, parts, text, unquote, variable_name};
pub use members::decorators;
use members::MemberSink;
use std::collections::BTreeMap;
use std::sync::Arc;
use ward_analysis_api::domain::ir::SyntaxNode;

/// The children of `export = value`.
const EXPORT_ASSIGNMENT_PARTS: usize = 3;

/// The key of the `declare global` declarations in [`FileDecls::modules`].
pub const GLOBAL: &str = "*global*";
const STATEMENT: &str = "statement";
const SINGLE: &str = "singleExpression";

#[derive(Default)]
struct DeclSink {
    decls: Vec<Arc<Decl>>,
    exports: Vec<Export>,
    modules: BTreeMap<String, Vec<Arc<Decl>>>,
}

impl DeclSink {
    fn add(&mut self, decl: Decl) {
        self.decls.push(Arc::new(decl));
    }
}

/// What the file of `tree`, whose text is `text`, declares.
pub fn read(tree: &SyntaxNode, text: &str) -> FileDecls {
    let mut sink = DeclSink::default();
    elements(tree, &mut sink);
    let imports: BTreeMap<String, Import> = crate::domain::scopes::import_bindings(tree)
        .into_iter()
        .map(|(local, member, specifier)| (local, Import { specifier, member }))
        .collect();
    let is_module = !imports.is_empty() || !sink.exports.is_empty() || sink.decls.iter().any(|decl| decl.has(Decl::EXPORTED));
    FileDecls { is_module, imports, decls: sink.decls, exports: sink.exports, modules: sink.modules, references: references(text) }
}

pub(super) fn references(text: &str) -> Vec<String> {
    let mut found = Vec::new();
    let mut in_block = false;
    for line in text.split('\n') {
        let trimmed = line.trim();
        // the lines of a block comment need no `*`: the TypeScript library opens with a licence
        if in_block || trimmed.starts_with("/*") {
            in_block = !trimmed.contains("*/");
            continue;
        }
        if !trimmed.is_empty() && !trimmed.starts_with("//") {
            break;
        }
        if let Some(reference) = reference(trimmed) {
            found.push(reference);
        }
    }
    found
}

/// `kind:value` of a `/// <reference kind="value" />` line.
fn reference(line: &str) -> Option<String> {
    let rest = line.strip_prefix("///")?.trim_start().strip_prefix("<reference")?;
    let trimmed = rest.trim_start();
    if trimmed.len() == rest.len() {
        return None;
    }
    let kind = ["lib", "path", "types"].into_iter().find(|kind| trimmed.starts_with(kind))?;
    let value = trimmed[kind.len()..].trim_start().strip_prefix('=')?.trim_start();
    let inner = value.strip_prefix(['"', '\''])?;
    let end = inner.find(['"', '\''])?;
    (end > 0).then(|| format!("{kind}:{}", &inner[..end]))
}

fn elements(node: &SyntaxNode, sink: &mut DeclSink) {
    for part in parts(node) {
        match part.kind.as_str() {
            "sourceElements" | "statementList" => elements(part, sink),
            "sourceElement" => {
                if let Some(statement) = child(part, STATEMENT) {
                    statement_of(statement, if has_token(part, "export") { Decl::EXPORTED } else { 0 }, sink);
                }
            }
            STATEMENT => statement_of(part, 0, sink),
            _ => {}
        }
    }
}

fn statement_of(statement: &SyntaxNode, flags: u32, sink: &mut DeclSink) {
    let all = if has_token(statement, "export") || flags != 0 { Decl::EXPORTED } else { 0 };
    for part in parts(statement) {
        match part.kind.as_str() {
            STATEMENT => statement_of(part, all, sink),
            "exportStatement" => export_statement(part, sink),
            "expressionStatement" => expression_statement(part, flags, sink),
            _ => declaration(part, all, sink),
        }
    }
}

/// What an `export` that stands behind the decorators of a class says: the tree holds it inside the
/// class declaration.
fn export_flags(class: &SyntaxNode) -> u32 {
    let flag = |token, flag| if has_token(class, token) { flag } else { 0 };
    flag("export", Decl::EXPORTED) | flag("default", Decl::DEFAULT)
}

fn declaration(node: &SyntaxNode, flags: u32, sink: &mut DeclSink) {
    match node.kind.as_str() {
        "variableStatement" => {
            for decl in variables(node, flags) {
                sink.add(decl);
            }
        }
        "functionDeclaration" => sink.add(function(node, flags)),
        "classDeclaration" => sink.add(class(node, flags | export_flags(node))),
        "interfaceDeclaration" => sink.add(interface(node, flags)),
        "typeAliasDeclaration" => sink.add(alias(node, flags)),
        "enumDeclaration" => sink.add(enumeration(node, flags)),
        "namespaceDeclaration" => namespace(node, flags, sink),
        _ => {}
    }
}

fn export_statement(node: &SyntaxNode, sink: &mut DeclSink) {
    let is_default = has_token(node, "default");
    let flags = Decl::EXPORTED | if is_default { Decl::DEFAULT } else { 0 };
    if let Some(block) = child(node, "exportFromBlock") {
        export_block(block, sink);
    } else if let Some(declared) = child(node, "declaration") {
        for part in parts(declared) {
            declaration(part, flags, sink);
        }
    } else if is_default {
        default_expression(child(node, SINGLE), flags, sink);
    } else if has_token(node, "=")
        && let Some(value) = child(node, SINGLE) {
            sink.exports.push(Export { exported: "=".to_owned(), local: text(value), specifier: String::new() });
        }
}

fn export_block(block: &SyntaxNode, sink: &mut DeclSink) {
    let specifier = child(block, "importFrom").map(|from| unquote(&string_of(from))).unwrap_or_default();
    if let Some(namespace) = child(block, "importNamespace") {
        let tokens = leaves(namespace);
        let exported = if tokens.len() > 1 { tokens[tokens.len() - 1].clone() } else { "*".to_owned() };
        sink.exports.push(Export { exported, local: "*".to_owned(), specifier });
        return;
    }
    if let Some(items) = child(block, "exportModuleItems") {
        for item in children(items, "exportAliasName") {
            let names = children(item, "moduleExportName");
            if let (Some(first), Some(last)) = (names.first(), names.last()) {
                sink.exports.push(Export { exported: unquote(&text(last)), local: unquote(&text(first)), specifier: specifier.clone() });
            }
        }
    }
}

fn string_of(from: &SyntaxNode) -> String {
    leaves(from).into_iter().find(|leaf| leaf.chars().count() > 1 && leaf.starts_with(['"', '\''])).unwrap_or_default()
}

fn expression_statement(node: &SyntaxNode, flags: u32, sink: &mut DeclSink) {
    let Some(expression) = child(node, "expressionSequence").and_then(|sequence| child(sequence, SINGLE)) else {
        return;
    };
    let found = parts(expression);
    if found.len() == 2 && text(found[0]) == "default" {
        default_expression(Some(found[1]), flags | Decl::EXPORTED | Decl::DEFAULT, sink);
    } else if found.len() == EXPORT_ASSIGNMENT_PARTS && text(found[0]) == "export" && text(found[1]) == "=" {
        sink.exports.push(Export { exported: "=".to_owned(), local: text(found[2]), specifier: String::new() });
    }
}

fn default_expression(expression: Option<&SyntaxNode>, flags: u32, sink: &mut DeclSink) {
    let Some(expression) = expression else {
        return;
    };
    match find(expression, "functionDeclaration") {
        Some(function_node) if child(expression, "anonymousFunction").is_some() => sink.add(function(function_node, flags)),
        _ if has_token(expression, "class") => sink.add(class(expression, flags)),
        _ => sink.exports.push(Export { exported: "default".to_owned(), local: text(expression), specifier: String::new() }),
    }
}

fn namespace(node: &SyntaxNode, flags: u32, sink: &mut DeclSink) {
    let mut inner = DeclSink::default();
    if let Some(statements) = child(node, "statementList") {
        elements(statements, &mut inner);
    }
    let literal = parts(node).into_iter().find(|part| part.children.is_empty() && part.kind == "StringLiteral");
    match (literal, child(node, "namespaceName")) {
        (Some(literal), _) => sink.modules.entry(unquote(&text(literal))).or_default().extend(inner.decls),
        (None, None) => sink.modules.entry(GLOBAL.to_owned()).or_default().extend(inner.decls),
        (None, Some(name)) => {
            let names: Vec<String> = children(name, "identifier").into_iter().map(text).collect();
            let Some((last, outer)) = names.split_last() else {
                return;
            };
            let mut current = Decl::namespace(last.clone(), inner.decls, flags);
            for name in outer.iter().rev() {
                current = Decl::namespace(name.clone(), vec![Arc::new(current)], flags);
            }
            sink.add(current);
        }
    }
}

fn variables(node: &SyntaxNode, flags: u32) -> Vec<Decl> {
    let is_const = child(node, "varModifier").is_some_and(|modifier| text(modifier) == "const");
    let Some(list) = child(node, "variableDeclarationList") else {
        return Vec::new();
    };
    children(list, "variableDeclaration")
        .into_iter()
        .filter_map(|declaration| variable_name(declaration).map(|name| variable(declaration, text(name), flags | if is_const { Decl::CONST } else { 0 })))
        .collect()
}

fn variable(declaration: &SyntaxNode, name: String, flags: u32) -> Decl {
    let annotation = child(declaration, "typeAnnotation");
    let ty = if annotation.is_none() && has_token(declaration, "=") {
        initial_type(declaration, flags & Decl::CONST != 0)
    } else {
        sigs::annotated(annotation)
    };
    Decl { kind: DeclKind::Variable, name, header: Header::default(), members: Vec::new(), ty, body: Vec::new(), flags }
}

/// The type that the initial value of an unannotated variable writes.
fn initial_type(declaration: &SyntaxNode, is_const: bool) -> TsType {
    let value = children(declaration, SINGLE).last().copied();
    let signature = value.filter(|_| is_const).and_then(|value| written_signature(declaration, value));
    signature.unwrap_or_else(|| sigs::simple_init(value, is_const))
}

/// The call signature of an arrow or function value that writes its return type, so that another
/// file knows what calling the constant gives. Nothing is inferred from the body.
fn written_signature(declaration: &SyntaxNode, value: &SyntaxNode) -> Option<TsType> {
    let wrapper = child(value, "anonymousFunction")?;
    let function = match parts(wrapper).as_slice() {
        [only] => *only,
        _ => wrapper,
    };
    let mut sig = sigs::of(child(function, "callSignature").unwrap_or(function));
    if !sig.returns.is_known() {
        return None;
    }
    // the type parameters of a generic arrow stand beside the value, not inside it
    if sig.type_params.is_empty() {
        sig.type_params = sigs::type_params(child(declaration, "typeParameters"));
    }
    Some(TsType::Fn(Box::new(sig)))
}

/// The function that `node` declares.
fn function(node: &SyntaxNode, flags: u32) -> Decl {
    let sig = sigs::of(child(node, "callSignature").unwrap_or(node));
    let header = Header { type_params: sig.type_params.clone(), calls: vec![sig], ..Header::default() };
    let implementation = if child(node, "functionBody").is_some() || has_token(node, "{") { Decl::IMPLEMENTATION } else { 0 };
    Decl { kind: DeclKind::Function, name: text(identifier(node)), header, members: Vec::new(), ty: TsType::Unknown, body: Vec::new(), flags: flags | implementation }
}

fn identifier(node: &SyntaxNode) -> &SyntaxNode {
    child(node, "identifier").unwrap_or(node)
}

fn class(node: &SyntaxNode, flags: u32) -> Decl {
    let mut members = MemberSink::default();
    let tail = child(node, "classTail");
    if let Some(tail) = tail {
        members::class_tail(tail, &mut members);
    }
    let mut extended = Vec::new();
    let mut implemented = Vec::new();
    if let Some(tail) = tail.filter(|tail| has_token(tail, "extends")) {
        extended.push(child(tail, SINGLE).map_or(TsType::Unknown, |base| parse(leaves(base))));
    }
    if let Some(heritage) = child(node, "classHeritage") {
        if let Some(clause) = child(heritage, "classExtendsClause") {
            // an expression, such as a mixin call, is a base that is not known
            extended.push(child(clause, "typeReference").map_or(TsType::Unknown, |base| parse(leaves(base))));
        }
        if let Some(clause) = child(heritage, "implementsClause") {
            implemented.extend(type_references(clause));
        }
    }
    let header = Header {
        type_params: sigs::type_params(child(node, "typeParameters")),
        extends_types: extended,
        implements_types: implemented,
        calls: Vec::new(),
        constructs: members.constructs,
        decorators: members::decorators(child(node, "decoratorList")),
    };
    let abstract_flag = if has_token(node, "abstract") { Decl::ABSTRACT } else { 0 };
    let name = child(node, "identifier").map_or_else(|| "default".to_owned(), text);
    Decl { kind: DeclKind::Class, name, header, members: members.members, ty: TsType::Unknown, body: Vec::new(), flags: flags | abstract_flag }
}

fn type_references(clause: &SyntaxNode) -> Vec<TsType> {
    find_all(clause, "typeReference").into_iter().map(|reference| parse(leaves(reference))).collect()
}

fn interface(node: &SyntaxNode, flags: u32) -> Decl {
    let mut members = MemberSink::default();
    if let Some(body) = child(node, "objectType") {
        members::object_type(body, &mut members);
    }
    let header = Header {
        type_params: sigs::type_params(child(node, "typeParameters")),
        extends_types: child(node, "interfaceExtendsClause").map(type_references).unwrap_or_default(),
        implements_types: Vec::new(),
        calls: members.calls,
        constructs: members.constructs,
        decorators: Vec::new(),
    };
    Decl { kind: DeclKind::Interface, name: text(identifier(node)), header, members: members.members, ty: TsType::Unknown, body: Vec::new(), flags }
}

fn alias(node: &SyntaxNode, flags: u32) -> Decl {
    let header = Header { type_params: sigs::type_params(child(node, "typeParameters")), ..Header::default() };
    let written = child(node, "type_").map(leaves).unwrap_or_default();
    let ty = parse(written.clone());
    let unread = ty == TsType::Unknown && is_never_untyped(&outline(written));
    let flags = flags | if unread { Decl::NOT_ANY } else { 0 };
    Decl { kind: DeclKind::Alias, name: text(identifier(node)), header, members: Vec::new(), ty, body: Vec::new(), flags }
}

fn enumeration(node: &SyntaxNode, flags: u32) -> Decl {
    let name = text(identifier(node));
    let mut sink = MemberSink::default();
    sink.enum_body(child(node, "enumBody"), &name);
    Decl { kind: DeclKind::Enum, name, header: Header::default(), members: sink.members, ty: TsType::Unknown, body: Vec::new(), flags }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reference_lines_name_their_kind_and_value() {
        assert_eq!(reference("/// <reference lib=\"es2015\" />"), Some("lib:es2015".to_owned()));
        assert_eq!(reference("///<reference types='node'/>"), Some("types:node".to_owned()));
        assert_eq!(reference("/// <referencelib=\"x\" />"), None);
        assert_eq!(references("/*! ***\nCopyright (c) someone\n\n*** */\n\n/// <reference lib=\"es5\" />\n/* one line */\n/// <reference lib=\"dom\" />\n"), ["lib:es5", "lib:dom"]);
        assert_eq!(references("// a\n/// <reference path=\"b.d.ts\" />\nlet x;\n/// <reference lib=\"c\" />"), ["path:b.d.ts"]);
    }
}
