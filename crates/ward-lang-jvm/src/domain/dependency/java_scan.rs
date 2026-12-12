//! The summary of a Java file from its syntax tree alone: its package, the types it declares, its
//! imports and the type names it uses. Declarations are qualified by their enclosing type, and the
//! type names come from the type positions.

use super::names::{add_external_candidates, children, dotted, qualify, text_of};
use std::collections::HashSet;
use ward_analysis_api::domain::ir::{FileSummary, Reference, SourceUnit, Span, Symbol, SyntaxNode};
use ward_analysis_api::domain::port::FileSummarizer;

const PACKAGE: &str = "packageDeclaration";
const IMPORT: &str = "importDeclaration";
const TYPE_DECLARATIONS: [&str; 5] = [
    "classDeclaration",
    "interfaceDeclaration",
    "enumDeclaration",
    "recordDeclaration",
    "annotationTypeDeclaration",
];
const TYPE_POSITIONS: [&str; 4] = ["typeType", "createdName", "expression", "qualifiedName"];

/// Summarizes Java files for the JVM resolver.
#[derive(Debug, Clone, Copy, Default)]
pub struct JavaFileSummarizer;

impl FileSummarizer for JavaFileSummarizer {
    fn summarize(&self, unit: &SourceUnit, tree: &SyntaxNode) -> FileSummary {
        let mut scan = Scan {
            declared: Vec::new(),
            references: Vec::new(),
            locals: HashSet::new(),
        };
        let package = scan.read_header(tree);
        scan.visit(tree, &package);
        add_external_candidates(&mut scan.references, &scan.locals, &scan.declared);
        FileSummary::declarations(
            unit.path(),
            scan.declared.clone(),
            scan.references,
            scan.declared,
        )
    }
}

struct Scan {
    declared: Vec<Symbol>,
    references: Vec<Reference>,
    locals: HashSet<String>,
}

fn reference(specifier: String, span: Span) -> Reference {
    Reference {
        specifier,
        span,
        type_checking: false,
    }
}

fn name_of(node: &SyntaxNode, kind: &str) -> String {
    children(node, kind).next().map(dotted).unwrap_or_default()
}

fn has_terminal(node: &SyntaxNode, text: &str) -> bool {
    node.children
        .iter()
        .any(|child| child.children.is_empty() && text_of(child) == text)
}

impl Scan {
    /// Reads the package and the imports, which are direct children of the unit.
    fn read_header(&mut self, root: &SyntaxNode) -> String {
        let mut package = String::new();
        for child in &root.children {
            if child.kind == PACKAGE {
                package = name_of(child, "qualifiedName");
                self.references.push(reference(format!("package:{package}"), child.span));
            } else if child.kind == IMPORT {
                let kind = if has_terminal(child, "static") {
                    "static"
                } else if has_terminal(child, "*") {
                    "on-demand"
                } else {
                    "import"
                };
                let name = name_of(child, "qualifiedName");
                self.references.push(reference(format!("{kind}:{name}"), child.span));
            }
        }
        package
    }

    fn visit(&mut self, node: &SyntaxNode, owner: &str) {
        let kind = node.kind.as_str();
        if kind == PACKAGE || kind == IMPORT {
            return;
        }
        if TYPE_DECLARATIONS.contains(&kind) {
            self.declare(node, owner);
            return;
        }
        if ["variableDeclaratorId", "lambdaParameters", "catchClause"].contains(&kind) {
            self.locals.extend(children(node, "identifier").map(dotted));
        }
        if TYPE_POSITIONS.contains(&kind) {
            let name = name_chain(node);
            if !name.is_empty() {
                self.references.push(reference(format!("name:{name}"), node.span));
            }
        }
        node.children.iter().for_each(|child| self.visit(child, owner));
    }

    /// Declares a type under its owner and visits its members with it as the owner.
    fn declare(&mut self, node: &SyntaxNode, owner: &str) {
        let qualified = qualify(owner, &name_of(node, "identifier"));
        self.declared.push(Symbol {
            name: qualified.clone(),
            span: node.span,
            kind: String::new(),
            detail: String::new(),
        });
        node.children.iter().for_each(|child| self.visit(child, &qualified));
    }
}

/// The dotted name at the start of a type position or expression, such as `Prices` of
/// `Prices.ZERO`. Reading stops at the first token that cannot continue a name, and skips
/// annotations, which are summarized on their own.
fn name_chain(node: &SyntaxNode) -> String {
    let mut chain = Chain::default();
    chain.walk(node);
    chain.segments.join(".")
}

#[derive(Default)]
struct Chain {
    segments: Vec<String>,
    last_was_identifier: bool,
}

impl Chain {
    /// Walks the leaves in order; true once the name has ended.
    fn walk(&mut self, node: &SyntaxNode) -> bool {
        if node.kind == "comment" || node.kind == "annotation" {
            return false;
        }
        if node.children.is_empty() {
            return self.accept(node);
        }
        node.children.iter().any(|child| self.walk(child))
    }

    fn accept(&mut self, leaf: &SyntaxNode) -> bool {
        let text = text_of(leaf);
        let started = !self.segments.is_empty();
        if !leaf.kind.starts_with('\'') && is_identifier(text) {
            if started && self.last_was_identifier {
                return true;
            }
            self.segments.push(text.to_owned());
            self.last_was_identifier = true;
            return false;
        }
        if text == "." && started && self.last_was_identifier {
            self.last_was_identifier = false;
            return false;
        }
        started
    }
}

fn is_identifier(text: &str) -> bool {
    let mut chars = text.chars();
    chars
        .next()
        .is_some_and(|first| first.is_ascii_alphabetic() || first == '_' || first == '$')
        && chars.all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '$')
}

#[cfg(test)]
mod tests {
    use super::is_identifier;

    #[test]
    fn identifiers_are_java_names_without_unicode() {
        assert!(is_identifier("Price"));
        assert!(is_identifier("$x_1"));
        assert!(!is_identifier("1x"));
        assert!(!is_identifier(""));
        assert!(!is_identifier("é"));
    }
}
