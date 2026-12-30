//! The one proof that another file of the application sends the header: an attribute of the project
//! whose filter sets it on every view, on every class that renders one. It reads here the attribute
//! and the controllers of one file.

use super::chain::type_name;
use super::summary::Summary;
use crate::domain::syntax::{attribute_names, child, children, descendants_of, text};
use std::collections::BTreeSet;
use ward_analysis_api::domain::ir::SyntaxNode;

/// The filter attributes whose `OnResultExecuting` runs before a result is written.
const FILTERS: [&str; 2] = ["ActionFilterAttribute", "ResultFilterAttribute"];

/// The calls that render a view from a controller.
const RENDERS: [&str; 3] = ["View", "PartialView", "ViewComponent"];

/// A class that may render a view.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Controller {
    pub name: String,
    pub is_abstract: bool,
    pub bases: BTreeSet<String>,
    pub attributes: BTreeSet<String>,
}

/// The name, whether it is abstract, the bases and the attributes, as the cache keeps them.
pub type Row = (String, bool, BTreeSet<String>, BTreeSet<String>);

impl Controller {
    pub fn row(&self) -> Row {
        (self.name.clone(), self.is_abstract, self.bases.clone(), self.attributes.clone())
    }

    pub fn of((name, is_abstract, bases, attributes): Row) -> Self {
        Self { name, is_abstract, bases, attributes }
    }
}

/// Adds to `found` the attributes that send the header and the classes that render views.
pub fn collect(node: &SyntaxNode, found: &mut Summary) {
    if let Some(class) = class_of(node) {
        let name = child(class, "identifier").map(text).unwrap_or_default();
        let bases: BTreeSet<String> = child(class, "class_base").map(|b| children(b, "base_type").chain(children(b, "class_type")).filter_map(type_name).collect()).unwrap_or_default();
        if sends_the_header(class, &bases) {
            found.guards.insert(short(&name));
        }
        if renders(class, &name, &bases) {
            let attributes = attribute_names(node).iter().map(|written| short(written)).collect();
            let is_abstract = node.children.iter().any(|c| c.fields.get("text").is_some_and(|t| t == "abstract"));
            found.controllers.push(Controller { name, is_abstract, bases, attributes });
        }
    }
    node.children.iter().for_each(|part| collect(part, found));
}

/// The class that the declaration `node` declares, with its modifiers and attributes.
fn class_of(node: &SyntaxNode) -> Option<&SyntaxNode> {
    if !matches!(node.kind.as_str(), "type_declaration" | "member_declaration") {
        return None;
    }
    child(node, "class_declaration").or_else(|| child(node, "type_declaration_body").and_then(|body| child(body, "class_declaration")))
}

/// An attribute as written, without its namespace and the `Attribute` suffix.
fn short(written: &str) -> String {
    let name = written.rsplit(['.', ':']).next().unwrap_or(written);
    name.strip_suffix("Attribute").unwrap_or(name).to_owned()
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

/// Whether the class is a filter attribute that sends the header with each view, and takes it from
/// none.
fn sends_the_header(class: &SyntaxNode, bases: &BTreeSet<String>) -> bool {
    let written = text(class);
    bases.iter().any(|base| FILTERS.contains(&base.as_str()))
        && !written.contains(".Remove(")
        && !written.contains(".Clear(")
        && descendants_of(class, "method_declaration").into_iter().any(|method| {
            let name = child(method, "member_name").unwrap_or(method);
            child(name, "identifier").is_some_and(|n| text(n) == "OnResultExecuting") && child(method, "method_body").and_then(|body| child(body, "block")).is_some_and(sends)
        })
}

/// Whether every path through `node` that renders a view writes the header: the write stands alone,
/// or under the test for a view or for a header not yet set, with no way out before it.
fn sends(node: &SyntaxNode) -> bool {
    if node.kind == "if_statement" {
        let condition = child(node, "boolean_expression").map(text).unwrap_or_default();
        let mut branches = children(node, "embedded_statement");
        return let_through(&condition) && branches.next().is_some_and(sends) && branches.next().is_none();
    }
    if node.kind == "expression_statement" {
        return writes_the_header(&text(node));
    }
    for part in &node.children {
        if sends(part) {
            return true;
        }
        if leaves(part) {
            return false;
        }
    }
    false
}

fn leaves(node: &SyntaxNode) -> bool {
    matches!(node.kind.as_str(), "return_statement" | "throw_statement" | "goto_statement") || node.children.iter().any(leaves)
}

/// `result is ViewResult`, or `!….Headers.ContainsKey("X-Frame-Options")`.
fn let_through(condition: &str) -> bool {
    let is_path = |path: &str| !path.is_empty() && path.chars().all(|c| c.is_alphanumeric() || matches!(c, '.' | '_'));
    let view = condition.strip_suffix("isViewResult").is_some_and(is_path);
    let unset = ["\"X-Frame-Options\"", "\"Content-Security-Policy\"", "HeaderNames.XFrameOptions"].iter().any(|header| {
        condition.strip_prefix('!').and_then(|rest| rest.strip_suffix(&format!(".Headers.ContainsKey({header})"))).is_some_and(is_path)
    });
    view || unset
}

/// A statement that sets `X-Frame-Options` to `DENY` or `SAMEORIGIN`, or a policy whose
/// `frame-ancestors` are `'none'` or `'self'`.
fn writes_the_header(statement: &str) -> bool {
    let Some((_, written)) = statement.split_once(".Headers") else { return false };
    let written = written.to_ascii_lowercase();
    let frame = ["\"x-frame-options\"", "headernames.xframeoptions"].iter().any(|name| {
        ["\"deny\"", "\"sameorigin\""].iter().any(|value| {
            [format!(".append({name},{value});"), format!(".add({name},{value});"), format!("[{name}]={value};")].contains(&written) || written == format!(".xframeoptions={value};")
        })
    });
    let policy = ["[\"content-security-policy\"]=\"", ".contentsecuritypolicy=\"", ".append(\"content-security-policy\",\""].iter().any(|start| {
        written.strip_prefix(start).is_some_and(|value| ["frame-ancestors 'none'", "frame-ancestors 'self'", "frame-ancestors'none'", "frame-ancestors'self'"].iter().any(|ancestors| value.contains(&format!("{ancestors};")) || value.contains(&format!("{ancestors}\""))))
    });
    frame || policy
}
