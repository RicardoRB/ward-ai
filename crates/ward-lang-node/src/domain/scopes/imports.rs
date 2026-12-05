//! The bindings of the imports of a file, read from their tokens, so that `import type` and a
//! type-only specifier bind type-only names; and the spans of the import statements, which the walk
//! skips.

use crate::domain::syntax::{child, leaf_text, leaves};
use ward_analysis_api::domain::ir::{Span, SyntaxNode};

const STRING: &str = "StringLiteral";
const TYPE_ONLY: &str = "typeOnlyModifier";
const DEFAULT: &str = "default";
const STAR: &str = "*";

/// One imported name.
pub(super) struct ImportBinding<'t> {
    /// The token of the local name.
    pub(super) local: &'t SyntaxNode,
    /// The member imported: `default`, `*` or a name.
    pub(super) member: String,
    /// The module named in the import.
    pub(super) specifier: String,
    /// Whether the name exists only for the type checker.
    pub(super) type_only: bool,
    /// From the start of the statement to the module name.
    pub(super) site: Span,
}

/// The imports of one tree.
#[derive(Default)]
pub(super) struct ImportScan<'t> {
    pub(super) bindings: Vec<ImportBinding<'t>>,
    pub(super) sites: Vec<Span>,
}

impl<'t> ImportScan<'t> {
    /// The imports under `tree`.
    pub(super) fn of(tree: &'t SyntaxNode) -> Self {
        let mut scan = Self::default();
        scan.collect(tree);
        scan
    }

    fn collect(&mut self, node: &'t SyntaxNode) {
        match node.kind.as_str() {
            "importStatement" => self.import_statement(node),
            "importEqualsDeclaration" => self.import_equals(node),
            _ => {
                for child in &node.children {
                    self.collect(child);
                }
            }
        }
    }

    fn import_statement(&mut self, statement: &'t SyntaxNode) {
        let block = child(statement, "importFromBlock");
        let literal = block.and_then(module_literal);
        let (Some(block), Some(literal)) = (block, literal) else {
            self.sites.push(statement.span);
            return;
        };
        let type_only = child(block, TYPE_ONLY).is_some();
        let specifier = unquote(leaf_text(literal));
        let site = site(statement, literal);
        for part in &block.children {
            match part.kind.as_str() {
                "importDefault" => {
                    if let Some(local) = leaves(part).first() {
                        self.add(local, DEFAULT, &specifier, type_only, site);
                    }
                }
                "importNamespace" => self.namespace(part, &specifier, type_only, site),
                "importModuleItems" => {
                    for item in part.children.iter().filter(|i| i.kind == "importAliasName") {
                        self.named(item, &specifier, type_only, site);
                    }
                }
                _ => {}
            }
        }
        self.sites.push(statement.span);
    }

    fn import_equals(&mut self, declaration: &'t SyntaxNode) {
        let found = leaves(declaration);
        if !found.iter().any(|leaf| leaf.kind == "'require'") {
            return;
        }
        let (Some(literal), Some(name)) = (found.iter().find(|l| l.kind == STRING), found.get(1))
        else {
            return;
        };
        let specifier = unquote(leaf_text(literal));
        self.add(name, STAR, &specifier, false, site(declaration, literal));
        self.sites.push(declaration.span);
    }

    fn namespace(&mut self, part: &'t SyntaxNode, specifier: &str, type_only: bool, site: Span) {
        let found = leaves(part);
        let (Some(first), Some(last)) = (found.first(), found.last()) else {
            return;
        };
        if leaf_text(first) == STAR {
            self.add(last, STAR, specifier, type_only, site);
        } else {
            self.add(first, DEFAULT, specifier, type_only, site);
        }
    }

    fn named(&mut self, item: &'t SyntaxNode, specifier: &str, type_only: bool, site: Span) {
        let exported = child(item, "moduleExportName")
            .map(leaves)
            .unwrap_or_default();
        let local = child(item, "importedBinding")
            .and_then(|binding| leaves(binding).first().copied())
            .or_else(|| exported.last().copied());
        let (Some(local), Some(member)) = (local, exported.first()) else {
            return;
        };
        let item_type_only = type_only || child(item, TYPE_ONLY).is_some();
        let name = if member.kind == STRING {
            unquote(leaf_text(member))
        } else {
            leaf_text(member).to_owned()
        };
        self.add(local, &name, specifier, item_type_only, site);
    }

    fn add(
        &mut self,
        local: &'t SyntaxNode,
        member: &str,
        specifier: &str,
        type_only: bool,
        site: Span,
    ) {
        self.bindings.push(ImportBinding {
            local,
            member: member.to_owned(),
            specifier: specifier.to_owned(),
            type_only,
            site,
        });
    }
}

fn module_literal(block: &SyntaxNode) -> Option<&SyntaxNode> {
    match child(block, "importFrom") {
        Some(from) => leaves(from).into_iter().find(|leaf| leaf.kind == STRING),
        None => block.children.iter().find(|leaf| leaf.kind == STRING),
    }
}

fn unquote(literal: &str) -> String {
    let chars: Vec<char> = literal.chars().collect();
    if chars.len() >= 2 {
        chars[1..chars.len() - 1].iter().collect()
    } else {
        literal.to_owned()
    }
}

/// From the first token of `from` to the end of `to`.
fn site(from: &SyntaxNode, to: &SyntaxNode) -> Span {
    let first = leaves(from).first().map_or(from.span, |leaf| leaf.span);
    let last = to.span;
    Span::new(
        first.start_line(),
        first.start_column(),
        last.end_line(),
        last.end_column(),
        first.start_offset(),
        last.end_offset(),
    )
    .unwrap_or(from.span)
}
