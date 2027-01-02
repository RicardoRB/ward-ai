//! One parse of a Kotlin source for the formatter: the significant tokens and comments in source
//! order, the facts of the tree the layout reads, and the line of the first syntax error, as
//! `KotlinParse` and `KotlinTreeWalk` give them.

use super::frontend::tok;
use super::lexer::{Lexeme, lex};
use super::parser::P;
use super::token::T;
use ward_frontend_core::infrastructure::rule_node::J;
use ward_frontend_core::infrastructure::source::Tok;
use std::collections::{HashMap, HashSet};

/// The rule that only matches newlines and semicolons, whose count a blank line changes.
const WHITESPACE_RULE: &str = "anysemi";
const ARGUMENT_LISTS: [&str; 3] = [
    "valueArguments",
    "functionValueParameters",
    "classParameters",
];
const SUPERTYPE_OWNERS: [&str; 2] = ["classDeclaration", "objectDeclaration"];

/// A token or comment the layout places; tokens are named by their first code point.
#[derive(Debug, Clone)]
pub(crate) struct Item {
    /// The ANTLR display name of the token type.
    pub(crate) name: &'static str,
    /// Index of the first code point.
    pub(crate) start: usize,
    /// Index of the code point after the last one.
    pub(crate) end: usize,
    /// The 1-based line.
    pub(crate) line: usize,
    /// Whether the token is a comment, on the hidden channel.
    pub(crate) comment: bool,
}

/// What the parse of a source gives the formatter.
pub(crate) struct KotlinParse {
    /// The source code points, which the item offsets refer to.
    pub(crate) chars: Vec<char>,
    /// The significant tokens and comments, without newlines and the end of the file.
    pub(crate) items: Vec<Item>,
    /// The rule kinds in pre-order with the line where each starts, the whitespace rule left out.
    pub(crate) rules: Vec<(&'static str, usize)>,
    /// The parentheses that open argument and parameter lists, by start.
    pub(crate) argument_lists: HashSet<usize>,
    /// The colons that introduce supertypes, by start.
    pub(crate) super_colons: HashSet<usize>,
    /// The start of the last token of the expression after each assignment sign, by the sign's start.
    pub(crate) continuations: HashMap<usize, usize>,
    /// The first line with a syntax error.
    pub(crate) error_line: Option<usize>,
}

impl KotlinParse {
    /// Parses `source` as a Kotlin file, or as a script when the file rule fails and the script rule
    /// accepts it.
    pub(crate) fn of(source: &str) -> Self {
        let chars: Vec<char> = source.chars().collect();
        let lexemes = match lex(&chars) {
            Ok(lexemes) => lexemes,
            Err((line, _)) => return Self::refused(chars, line),
        };
        let file = parse(&lexemes, P::kotlin_file);
        let tree = match file {
            Ok(tree) => tree,
            Err(line) => match parse(&lexemes, P::script) {
                Ok(tree) => tree,
                Err(_) => return Self::refused(chars, line),
            },
        };
        let mut walk = Walk::default();
        walk.visit(&tree);
        let items = lexemes
            .iter()
            .filter(|l| l.hidden || (l.t != T::Eof && l.t != T::Nl))
            .map(|l| Item {
                name: if l.hidden { "comment" } else { l.t.name() },
                start: l.start,
                end: l.start + l.len,
                line: l.line,
                comment: l.hidden,
            })
            .collect();
        Self {
            chars,
            items,
            rules: walk.rules,
            argument_lists: walk.argument_lists,
            super_colons: walk.super_colons,
            continuations: walk.continuations,
            error_line: None,
        }
    }

    fn refused(chars: Vec<char>, line: usize) -> Self {
        Self {
            chars,
            items: Vec::new(),
            rules: Vec::new(),
            argument_lists: HashSet::new(),
            super_colons: HashSet::new(),
            continuations: HashMap::new(),
            error_line: Some(line),
        }
    }

    /// The text of `item`.
    pub(crate) fn text(&self, item: &Item) -> String {
        self.chars[item.start..item.end].iter().collect()
    }
}

fn parse(lexemes: &[Lexeme], start: fn(&mut P) -> Option<J>) -> Result<J, usize> {
    let (types, tokens): (Vec<T>, Vec<Tok>) = lexemes
        .iter()
        .filter(|l| !l.hidden)
        .map(|l| (l.t, tok(l)))
        .unzip();
    let mut parser = P::new(types, tokens, u64::MAX, false);
    start(&mut parser).ok_or_else(|| parser.error_position().0)
}

fn offset(tok: &Tok) -> usize {
    usize::try_from(tok.start).unwrap_or(0)
}

/// The first and last token of a node, when it has one.
fn first_token(node: &J) -> Option<&Tok> {
    match node {
        J::T(tok) | J::W(tok, _) | J::E(_, tok) => Some(tok),
        J::R(_, children) => children.iter().find_map(first_token),
        J::C(_) => None,
    }
}

fn last_token(node: &J) -> Option<&Tok> {
    match node {
        J::T(tok) | J::W(tok, _) => Some(tok),
        J::R(_, children) => children.iter().rev().find_map(last_token),
        J::E(..) | J::C(_) => None,
    }
}

/// The facts `KotlinTreeWalk` collects in one pre-order walk.
#[derive(Default)]
struct Walk {
    rules: Vec<(&'static str, usize)>,
    argument_lists: HashSet<usize>,
    super_colons: HashSet<usize>,
    continuations: HashMap<usize, usize>,
}

impl Walk {
    fn visit(&mut self, node: &J) {
        let (kind, children): (&'static str, &[J]) = match node {
            J::R(kind, children) => (kind, children),
            J::E(kind, _) => (kind, &[]),
            J::T(_) | J::W(..) | J::C(_) => return,
        };
        let start = first_token(node);
        if kind != WHITESPACE_RULE {
            self.rules.push((kind, start.map_or(1, |t| t.line)));
        }
        if let Some(start) = start.filter(|_| ARGUMENT_LISTS.contains(&kind)) {
            self.argument_lists.insert(offset(start));
        }
        if SUPERTYPE_OWNERS.contains(&kind) {
            self.add_super_colons(children);
        }
        for (index, child) in children.iter().enumerate() {
            self.visit(child);
            self.add_continuation(children, index);
        }
    }

    fn add_super_colons(&mut self, children: &[J]) {
        for child in children {
            if let J::T(tok) = child
                && tok.kind == T::Colon.name()
            {
                self.super_colons.insert(offset(tok));
            }
        }
    }

    /// Maps an assignment sign, and the expression after any newlines, to the expression's end.
    fn add_continuation(&mut self, children: &[J], index: usize) {
        let J::T(sign) = &children[index] else {
            return;
        };
        if sign.kind != T::Assignment.name() {
            return;
        }
        let expression = children[index + 1..]
            .iter()
            .find(|c| !matches!(c, J::T(t) if t.kind == T::Nl.name()));
        if let Some(stop) = expression
            .filter(|e| matches!(e, J::R(..)))
            .and_then(last_token)
        {
            self.continuations.insert(offset(sign), offset(stop));
        }
    }
}
