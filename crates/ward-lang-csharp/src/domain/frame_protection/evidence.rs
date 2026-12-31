//! What one file shows about serving a page: pages and HTML it writes, what it cannot be read to
//! write, and what it does to the application object. Code that only runs in development counts for
//! nothing.

use super::chain::{Chain, Link, sole_chain, type_name};
use super::content::is_written;
use super::objects::Objects;
use super::summary::{Serving, Summary};
use super::tables::{OF_VIEWS, PAGE_BASES, PAGE_CALLS, PAGE_TYPES, STATIC_CALLS, VIEW_HELPERS};
use super::values::Values;
use super::{development, pipeline, response};
use crate::domain::syntax::{child, children, has_token, is_assignment};
use ward_analysis_api::domain::ir::SyntaxNode;

/// Whether the code a node is in writes a response body and whether it sets the content type.
#[derive(Default)]
struct Scope {
    writes: bool,
    typed: bool,
}

struct Reader<'a> {
    objects: &'a Objects,
    values: &'a Values<'a>,
    found: Summary,
    scope: Scope,
}

/// Fills the evidence of `found` from the file whose tree is `root`.
pub fn read(root: &SyntaxNode, objects: &Objects, values: &Values, found: Summary) -> Summary {
    let mut reader = Reader { objects, values, found, scope: Scope::default() };
    reader.scoped(root, false);
    reader.found
}

impl Reader<'_> {
    /// Reads `node`; `compared` is set inside what only compares, which writes nothing.
    fn visit(&mut self, node: &SyntaxNode, compared: bool) {
        match node.kind.as_str() {
            "if_statement" => self.branches(node, compared),
            "lambda_expression" | "method_declaration" | "local_function_declaration" => self.scoped(node, compared),
            "using_directive" => {}
            "primary_expression" if node.children.len() >= 2 => self.chain(&Chain::of(node), compared),
            _ => {
                self.node(node, compared);
                let compared = compared || compares(node);
                node.children.iter().for_each(|part| self.visit(part, compared));
            }
        }
    }

    fn node(&mut self, node: &SyntaxNode, compared: bool) {
        match node.kind.as_str() {
            "class_base" => self.found.serves_other_page(names_page_base(node)),
            "Simple_Identifier" => identifier(node, &mut self.found),
            "expression" if is_assignment(node) => self.assignment(node),
            "object_creation_expression" | "array_creation_expression" => self.found.serves(Serving::Doubt, response::unwritten_result(self.values, node)),
            "member_initializer" | "element_initializer" => self.found.serves(Serving::Doubt, node.children.iter().any(|part| pipeline::is_application(self.objects, part))),
            kind if node.children.is_empty() && kind.contains("String") && !compared => self.found.serves_other_page(is_html(node)),
            _ => {}
        }
    }

    /// Reads an `if`, without the branch that only runs in development.
    fn branches(&mut self, node: &SyntaxNode, compared: bool) {
        let development = child(node, "boolean_expression").and_then(development::branch);
        let mut branch = 0;
        for part in &node.children {
            if part.kind == "embedded_statement" {
                let skipped = development == Some(branch);
                branch += 1;
                if skipped {
                    continue;
                }
            }
            self.visit(part, compared);
        }
    }

    /// Reads a body; a raw write in it with no content type in sight is one a browser may sniff as
    /// HTML.
    fn scoped(&mut self, node: &SyntaxNode, compared: bool) {
        let outer = std::mem::take(&mut self.scope);
        node.children.iter().for_each(|part| self.visit(part, compared));
        self.found.serves(Serving::Doubt, self.scope.writes && !self.scope.typed);
        self.scope = outer;
    }

    fn chain(&mut self, chain: &Chain, compared: bool) {
        calls(chain, &mut self.found);
        self.found.serves_other_page(names_html(chain, compared));
        self.found.serves(Serving::Doubt, response::unwritten_argument(self.values, chain));
        self.scope.writes |= response::writes_raw(self.objects, chain);
        pipeline::calls(self.objects, chain, &mut self.found);
        pipeline::additions(self.objects, chain, &mut self.found);
        let comparing: Vec<usize> = chain.calls().filter(|(_, m, _)| matches!(m.as_str(), "Equals" | "StartsWith" | "EndsWith" | "Contains")).map(|(at, _, _)| at).collect();
        self.visit(chain.root, compared);
        for (at, link) in chain.links.iter().enumerate() {
            match link {
                Link::Call(arguments) | Link::Index(arguments) => {
                    let compared = compared || comparing.contains(&at);
                    arguments.iter().for_each(|a| self.visit(a, compared));
                }
                Link::Member(_, generics) => generics.iter().for_each(|g| self.visit(g, compared)),
            }
        }
    }

    fn assignment(&mut self, node: &SyntaxNode) {
        let (Some(target), Some(value)) = (node.children.first(), node.children.last()) else { return };
        let local = sole_chain(target).and_then(|c| c.root_name().filter(|_| c.links.is_empty()));
        self.found.serves(Serving::Doubt, pipeline::is_application(self.objects, value) && !local.is_some_and(|name| self.objects.apps.contains(&name)));
        if !response::is_content_type(self.objects, target) {
            return;
        }
        if is_written(value, self.values) {
            self.scope.typed = true;
        } else {
            self.found.serves(Serving::Doubt, true);
        }
    }
}

/// What the chain calls, whatever it calls it on.
fn calls(chain: &Chain, found: &mut Summary) {
    for (at, method, _) in chain.calls() {
        let method = method.as_str();
        let page = PAGE_CALLS.contains(&method) || (at == 0 && VIEW_HELPERS.contains(&method));
        found.serves(Serving::Page, page);
        found.other_page |= page && !OF_VIEWS.contains(&method);
        found.serves(Serving::Files, STATIC_CALLS.contains(&method));
        // a content type looked up from a file name may be HTML
        found.serves(Serving::Doubt, method == "TryGetContentType");
    }
}

/// `MediaTypeNames.Text.Html`, and the types that render components.
fn names_html(chain: &Chain, compared: bool) -> bool {
    let html = chain.names("MediaTypeNames") && chain.names("Html");
    (html && !compared) || PAGE_TYPES.iter().any(|t| chain.names(t))
}

fn names_page_base(node: &SyntaxNode) -> bool {
    children(node, "base_type").filter_map(type_name).any(|name| PAGE_BASES.contains(&name.as_str()))
}

fn identifier(node: &SyntaxNode, found: &mut Summary) {
    let name = node.fields.get("text").map_or("", String::as_str);
    found.serves_other_page(PAGE_TYPES.contains(&name));
    found.serves(Serving::Doubt, name == "FileExtensionContentTypeProvider");
}

/// A literal that holds an HTML media type.
fn is_html(literal: &SyntaxNode) -> bool {
    let written = literal.fields.get("text").map_or(String::new(), |t| t.to_ascii_lowercase());
    written.contains("text/html") || written.contains("application/xhtml+xml")
}

/// Whether a node compares what is inside it: `==`, `!=` or a pattern.
fn compares(node: &SyntaxNode) -> bool {
    node.kind == "pattern" || node.kind == "switch_label" || (node.kind == "operator_expression" && (has_token(node, "==") || has_token(node, "!=")))
}
