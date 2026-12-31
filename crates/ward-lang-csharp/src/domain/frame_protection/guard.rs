//! The one proof that another file of the application sends the header: an attribute of the project
//! whose filter writes it on every view, carried by every class that renders one. The form is
//! closed: whatever it does not list is not proven. This reads what one file says about it.

use super::header::Header;
use super::literal::Literals;
use super::summary::Summary;
use crate::domain::syntax::{attribute_names, child, children, descendants_of, has_token, is_assignment, text};
use std::collections::BTreeSet;
use ward_analysis_api::domain::ir::SyntaxNode;

/// The calls that render a view from a controller.
const RENDERS: [&str; 3] = ["View", "PartialView", "ViewComponent"];

/// A class that may render a view.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Controller {
    pub name: String,
    pub is_abstract: bool,
    pub bases: BTreeSet<String>,
    /// The attributes as written, without the `Attribute` suffix.
    pub attributes: BTreeSet<String>,
    pub namespace: String,
    /// The namespaces its file imports, and `=Name` for each alias.
    pub usings: BTreeSet<String>,
}

/// The fields of a controller as the cache keeps them.
pub type Row = (String, bool, BTreeSet<String>, BTreeSet<String>, String, BTreeSet<String>);

impl Controller {
    pub fn row(&self) -> Row {
        (self.name.clone(), self.is_abstract, self.bases.clone(), self.attributes.clone(), self.namespace.clone(), self.usings.clone())
    }

    pub fn of((name, is_abstract, bases, attributes, namespace, usings): Row) -> Self {
        Self { name, is_abstract, bases, attributes, namespace, usings }
    }

    /// Whether an attribute it carries names the guard `full`, as C# resolves the written name.
    pub fn carries(&self, full: &str, global_usings: &BTreeSet<String>) -> bool {
        let (namespace, name) = full.rsplit_once('.').unwrap_or(("", full));
        let inside = namespace.is_empty() || self.namespace == namespace || self.namespace.strip_prefix(namespace).is_some_and(|rest| rest.starts_with('.'));
        let visible = inside || self.usings.contains(namespace) || global_usings.contains(namespace);
        self.attributes.iter().any(|written| {
            let written = written.strip_prefix("global::").unwrap_or(written);
            written == full || written == name && visible && !self.usings.contains(&format!("={name}"))
        })
    }
}

/// What the names of one file are written under.
struct Scope<'a> {
    namespace: String,
    usings: BTreeSet<String>,
    literals: &'a Literals,
}

/// Adds to `found` the guards, the classes that render views and the global usings of the file.
pub fn collect(root: &SyntaxNode, literals: &Literals, found: &mut Summary) {
    let mut scope = Scope { namespace: String::new(), usings: BTreeSet::new(), literals };
    for using in descendants_of(root, "using_directive") {
        let Some(name) = child(using, "namespace_or_type_name").map(text) else { continue };
        let alias = child(using, "identifier").map(|alias| format!("={}", text(alias)));
        if has_token(using, "global") && alias.is_none() {
            found.global_usings.insert(name.clone());
        }
        scope.usings.insert(alias.unwrap_or(name));
    }
    scope.namespace = descendants_of(root, "file_scoped_namespace_declaration").first().and_then(|one| child(one, "qualified_identifier")).map(text).unwrap_or_default();
    visit(root, &scope, found);
}

fn visit(node: &SyntaxNode, scope: &Scope, found: &mut Summary) {
    if node.kind == "namespace_declaration" {
        let name = child(node, "qualified_identifier").map(text).unwrap_or_default();
        let namespace = if scope.namespace.is_empty() { name } else { format!("{}.{name}", scope.namespace) };
        let inner = Scope { namespace, usings: scope.usings.clone(), literals: scope.literals };
        node.children.iter().for_each(|part| visit(part, &inner, found));
        return;
    }
    if let Some(class) = class_of(node) {
        declared(node, class, scope, found);
    }
    node.children.iter().for_each(|part| visit(part, scope, found));
}

fn declared(declaration: &SyntaxNode, class: &SyntaxNode, scope: &Scope, found: &mut Summary) {
    let name = child(class, "identifier").map(text).unwrap_or_default();
    let bases: BTreeSet<String> = child(class, "class_base").map(|list| list.children.iter().filter_map(super::chain::type_name).collect()).unwrap_or_default();
    if is_guard(declaration, class, &bases, scope.literals) {
        let short = name.strip_suffix("Attribute").unwrap_or(&name);
        let full = if scope.namespace.is_empty() { short.to_owned() } else { format!("{}.{short}", scope.namespace) };
        found.guards.insert(full);
    }
    if renders(class, &name, &bases) {
        let attributes = attribute_names(declaration).into_iter().collect();
        let is_abstract = has_token(declaration, "abstract");
        found.controllers.push(Controller { name, is_abstract, bases, attributes, namespace: scope.namespace.clone(), usings: scope.usings.clone() });
    }
}

/// The class that the declaration `node` declares, with its modifiers and attributes.
fn class_of(node: &SyntaxNode) -> Option<&SyntaxNode> {
    if !matches!(node.kind.as_str(), "type_declaration" | "member_declaration") {
        return None;
    }
    child(node, "class_declaration").or_else(|| child(node, "type_declaration_body").and_then(|body| child(body, "class_declaration")))
}

fn renders(class: &SyntaxNode, name: &str, bases: &BTreeSet<String>) -> bool {
    let named = |n: &str| n.ends_with("Controller") || n == "ControllerBase";
    named(name) || bases.iter().any(|base| named(base)) || descendants_of(class, "primary_expression").into_iter().any(calls_a_view)
}

fn calls_a_view(node: &SyntaxNode) -> bool {
    let written = text(node);
    let written = written.strip_prefix("this.").unwrap_or(&written);
    RENDERS.iter().any(|render| written.strip_prefix(render).is_some_and(|rest| rest.starts_with('(')))
}

/// Whether the class is an `ActionFilterAttribute`, inherited, whose one override is an
/// `OnResultExecuting` that writes the header with each view.
fn is_guard(declaration: &SyntaxNode, class: &SyntaxNode, bases: &BTreeSet<String>, literals: &Literals) -> bool {
    let head = text(declaration);
    if !bases.contains("ActionFilterAttribute") || has_token(declaration, "partial") || head.contains("Inherited=false") || head.contains("OnResultExecutionAsync") {
        return false;
    }
    let members: Vec<&SyntaxNode> = child(class, "class_body").map(|body| children(body, "member_declaration").collect()).unwrap_or_default();
    let mut overrides = members.into_iter().filter(|member| has_token(member, "override") || children(member, "modifier").any(|modifier| text(modifier) == "override"));
    let (Some(only), None) = (overrides.next(), overrides.next()) else { return false };
    let Some(method) = descendants_of(only, "method_declaration").into_iter().next() else { return false };
    let named = child(method, "member_name").unwrap_or(method);
    if !child(named, "identifier").is_some_and(|name| text(name) == "OnResultExecuting") {
        return false;
    }
    let parameter = descendants_of(method, "parameter").into_iter().next().and_then(|one| child(one, "identifier")).map(text);
    let block = child(method, "method_body").and_then(|body| child(body, "block"));
    parameter.zip(block).is_some_and(|(context, block)| {
        let copies = copies_of_the_result(block, &context);
        Writer { context, copies, literals }.writes(block, &Under::default())
    })
}

/// The locals of the block declared from `context.Result` and mentioned once more, in a test, in a
/// method that never assigns `context.Result`.
fn copies_of_the_result(block: &SyntaxNode, context: &str) -> BTreeSet<String> {
    let result = format!("{context}.Result");
    let replaced = descendants_of(block, "expression").into_iter().any(|node| is_assignment(node) && node.children.first().is_some_and(|to| text(to) == result));
    if replaced {
        return BTreeSet::new();
    }
    let mentions = |name: &str| descendants_of(block, "identifier").into_iter().filter(|one| text(one) == name).count();
    let statements = child(block, "statement_list").into_iter().flat_map(|list| &list.children);
    statements
        .flat_map(|statement| descendants_of(statement, "local_variable_declarator"))
        .filter(|one| matches!(one.children.as_slice(), [_, _, value] if text(value) == result))
        .filter_map(|one| one.children.first().map(text))
        .filter(|name| mentions(name) == 2)
        .collect()
}

/// The tests that a write stands under.
#[derive(Default, Clone, Copy)]
struct Under {
    view: bool,
    unset: Option<Header>,
}

struct Writer<'a> {
    /// The name of the parameter of `OnResultExecuting`.
    context: String,
    /// Locals that hold its result.
    copies: BTreeSet<String>,
    literals: &'a Literals,
}

impl Writer<'_> {
    /// Whether every run of `node` that renders a view writes a header.
    fn writes(&self, node: &SyntaxNode, under: &Under) -> bool {
        match node.kind.as_str() {
            "if_statement" => self.tested(node, *under),
            "expression_statement" => self.wrote(node).is_some_and(|header| under.unset.is_none_or(|tested| tested == header)),
            "statement_list" => self.in_order(node, under),
            "block" | "statement" | "embedded_statement" | "selection_statement" => node.children.iter().any(|part| self.writes(part, under)),
            _ => false,
        }
    }

    fn in_order(&self, list: &SyntaxNode, under: &Under) -> bool {
        for statement in &list.children {
            if self.writes(statement, under) {
                return true;
            }
            if leaves(statement) {
                return false;
            }
        }
        false
    }

    /// An `if` with no `else` whose test lets every view without the header through.
    fn tested(&self, node: &SyntaxNode, mut under: Under) -> bool {
        let condition = child(node, "boolean_expression").map(text).unwrap_or_default();
        let mut branches = children(node, "embedded_statement");
        let (Some(then), None) = (branches.next(), branches.next()) else { return false };
        let of_a_view = condition == format!("{}.ResultisViewResult", self.context) || condition.strip_suffix("isViewResult").is_some_and(|tested| self.copies.contains(tested));
        if of_a_view && !under.view {
            under.view = true;
        } else if let Some(header) = self.unset(&condition).filter(|_| under.unset.is_none()) {
            under.unset = Some(header);
        } else {
            return false;
        }
        self.writes(then, &under)
    }

    fn headers(&self) -> String {
        format!("{}.HttpContext.Response.Headers", self.context)
    }

    /// The header of `!….Response.Headers.ContainsKey("…")`.
    fn unset(&self, condition: &str) -> Option<Header> {
        let name = condition.strip_prefix('!')?.strip_prefix(&self.headers())?.strip_prefix(".ContainsKey(")?.strip_suffix(')')?;
        Header::named(name)
    }

    /// The header a statement writes to the response with a value that stops other sites.
    fn wrote(&self, statement: &SyntaxNode) -> Option<Header> {
        let written = text(statement);
        super::header::protects(written.strip_prefix(&self.headers())?, self.literals, &statement.span)
    }
}

fn leaves(node: &SyntaxNode) -> bool {
    matches!(node.kind.as_str(), "return_statement" | "throw_statement" | "goto_statement") || node.children.iter().any(leaves)
}
