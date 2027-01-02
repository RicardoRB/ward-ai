//! Valid TypeScript and JavaScript that tree-sitter-typescript 0.23 and tree-sitter-javascript
//! reject or read wrongly, as repairs of the shared loop ([`ward_frontend_core::infrastructure::repair`]).
//! Every repair overwrites bytes of the parse text or inserts a sign, so every offset stays, and
//! the builder reads the words from the original text.

mod additions;
mod blanking;
mod code;
mod edits;
mod functions;
mod jsx;
mod lines;
mod lists;
mod loose_names;
mod modules;
mod names;
mod separators;
#[cfg(test)]
mod tests;
mod templates;
mod types;
mod view;

use super::classes::accessor_gap;
use super::flow::lexer::Jsx;
use ward_frontend_core::infrastructure::repair::{self, Failure, Grammar, Lists, ParseText, Repaired, RepairExample, rejected_at};
use ward_frontend_core::infrastructure::syntax_error::position;
use std::cell::Cell;
use tree_sitter::{Language, Node, Parser, Tree};
use view::View;

/// The children of a type parameter list of one parameter: `<`, the parameter and `>`.
const SINGLE_PARAMETER_LIST_CHILDREN: u32 = 3;

/// The grammar that a text is read with.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Flavor {
    TypeScript,
    Tsx,
    JavaScript,
}

impl Flavor {
    fn name(self) -> &'static str {
        match self {
            Self::TypeScript => "typescript",
            Self::Tsx => "tsx",
            Self::JavaScript => "javascript",
        }
    }

    fn lists(self) -> Lists<'static, View> {
        match self {
            Self::TypeScript => lists::TYPESCRIPT,
            Self::Tsx => lists::TSX,
            Self::JavaScript => lists::JAVASCRIPT,
        }
    }
}

/// One parse of `original` on the loop.
struct Ecma<'a> {
    flavor: Flavor,
    original: &'a str,
    /// Where the first parse failed: the place a broken file is reported at.
    first: Cell<Option<(usize, usize)>>,
}

impl Grammar for Ecma<'_> {
    type Tokens = View;

    fn name(&self) -> &'static str {
        self.flavor.name()
    }

    fn language(&self) -> Language {
        match self.flavor {
            Flavor::TypeScript => tree_sitter_typescript::LANGUAGE_TYPESCRIPT.into(),
            Flavor::Tsx => tree_sitter_typescript::LANGUAGE_TSX.into(),
            Flavor::JavaScript => tree_sitter_javascript::LANGUAGE.into(),
        }
    }

    fn lex(&self, text: &str) -> View {
        match self.flavor {
            Flavor::TypeScript => View::of(text, Jsx::Off, false),
            Flavor::Tsx => View::of(text, Jsx::Tsx, false),
            Flavor::JavaScript => View::of(text, Jsx::On, true),
        }
    }

    /// Only TypeScript is read wrongly without an error: type arguments before a template and a
    /// line break between `export` and `default`.
    fn may_rewrite(&self, text: &str) -> bool {
        templates::may_have_type_arguments(text) || modules::may_join_default_export(text)
    }

    /// The place is that of the first token that no version of the parser accepted: the `ERROR`
    /// node of a tree can start anywhere before it, also at the start of the file, and would not move
    /// later when a repair takes an error away.
    fn failure(&self, parser: &mut Parser, tree: &Tree, _: &View, parsed: &ParseText) -> Option<Failure> {
        let error = first_error(tree.root_node(), self.original)?;
        if self.first.get().is_none() {
            self.first.set(Some(position(error, self.original)));
        }
        // A tolerated error before the one that counts is rejected first, and does not move.
        let rejected = parsed.in_source(rejected_at(parser, parsed.whole, parsed.tree)).max(error.start_byte());
        Some(Failure { start: rejected, end: error.end_byte().max(rejected), rejected: error.start_byte() })
    }
}

/// The tree of `original` and the text it was parsed from, or the place of the first syntax error
/// of the parse without repairs.
pub(super) fn parse(original: &str, flavor: Flavor) -> Result<Repaired, (usize, usize)> {
    let grammar = Ecma { flavor, original, first: Cell::new(None) };
    // tree-sitter lexers stop at a NUL byte; U+0001 lexes the same inside strings and comments.
    let text = original.replace('\0', "\u{1}");
    let repaired = repair::parse(&grammar, &flavor.lists(), text).ok_or((1, 1))?;
    match repaired.failure {
        None => Ok(repaired),
        Some(_) => Err(grammar.first.get().unwrap_or((1, 1))),
    }
}

/// The examples of the rewrites and repairs of TypeScript (`tsx` for those of `.tsx` files only)
/// and JavaScript.
pub(crate) fn repair_examples() -> Vec<RepairExample> {
    let of = |language: &'static str, lists: Lists<'static, View>| {
        lists.rewrites.iter().chain(lists.repairs).map(move |repair| RepairExample {
            language,
            repair: repair.name,
            text: repair.example,
        })
    };
    let typescript: Vec<_> = of("typescript", lists::TYPESCRIPT).collect();
    let tsx_only = of("tsx", lists::TSX).filter(|example| !typescript.iter().any(|other| other.repair == example.repair));
    let tsx: Vec<_> = tsx_only.collect();
    typescript.into_iter().chain(tsx).chain(of("javascript", lists::JAVASCRIPT)).collect()
}

/// The first `ERROR` or `MISSING` node under `node`.
fn first_error<'t>(node: Node<'t>, text: &str) -> Option<Node<'t>> {
    if !node.has_error() {
        return None;
    }
    if (node.is_error() || node.is_missing())
        && !empty_type_parameters(node)
        && !bare_ampersand(node)
        && !node.parent().is_some_and(|p| accessor_gap(p, text).is_some_and(|(a, _)| a.next_sibling() == Some(node)))
    {
        return Some(node);
    }
    let mut cursor = node.walk();
    node.children(&mut cursor).collect::<Vec<_>>().into_iter().find_map(|child| first_error(child, text))
}

/// A `&` in JSX text that starts no character reference: tree-sitter reports an error, while the
/// ANTLR lexer reads it as text.
/// The same `&` inside the string of a JSX attribute, which the ANTLR lexer keeps in the string.
fn bare_ampersand(node: Node) -> bool {
    node.is_error()
        && node.parent().is_some_and(|p| {
            p.kind() == "jsx_element" || p.kind() == "string" && p.parent().is_some_and(|a| a.kind() == "jsx_attribute")
        })
        && node.child(0).is_some_and(|c| c.kind() == "&")
}

/// `<>`: tree-sitter-typescript conjures a missing name for it, while the ANTLR grammar takes
/// type parameters without any (rule `no-empty-type-parameters` reports them).
fn empty_type_parameters(node: Node) -> bool {
    node.is_missing()
        && node.kind() == "type_identifier"
        && node.parent().is_some_and(|parameter| {
            parameter.kind() == "type_parameter"
                && parameter.child_count() == 1
                && parameter
                    .parent()
                    .is_some_and(|list| list.kind() == "type_parameters" && list.child_count() == SINGLE_PARAMETER_LIST_CHILDREN)
        })
}
