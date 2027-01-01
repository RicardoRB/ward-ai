//! What the token trees of macros write: their arguments, and the arms of their definitions.
use super::{Call, Piece, Texts, starts_a_coroutine};
use ra_ap_syntax::{AstToken, NodeOrToken, SyntaxElement, SyntaxKind, SyntaxNode, SyntaxToken, ast};
use std::collections::BTreeMap;

/// The operators of three and of two characters; `=>` and `->` are no operation.
const THREE: [&str; 2] = ["<<=", ">>="];
const TWO: [&str; 18] = ["<<", ">>", "&&", "||", "==", "!=", "<=", ">=", "+=", "-=", "*=", "/=", "%=", "&=", "|=", "^=", "=>", "->"];

/// The characters that operators are made of.
const OPERATOR_CHARACTERS: &str = "+-*/%&|^<>!=";

/// The elements of a macro call: its name, `!` and its tree.
const CALL: usize = 3;

/// The elements of a call of a metavariable: `$`, its name, `!` and its tree.
const METAVARIABLE_CALL: usize = 4;

/// The elements of a definition: `macro_rules`, `!`, the name and its tree.
const RULES: usize = 4;

/// The elements of a definition whose name is a metavariable, which `$` adds one to.
const DYNAMIC_RULES: usize = RULES + 1;

/// Where the definitions found in token trees go, and where the walk of a tree stands.
pub(super) struct Found<'a> {
    texts: &'a mut Texts,
    /// How many repetitions deep the matcher of the arm binds each metavariable.
    bound: BTreeMap<String, u32>,
    /// How many repetitions of the transcriber the walk is in.
    depth: u32,
}

impl<'a> Found<'a> {
    pub(super) fn of(texts: &'a mut Texts) -> Self {
        Self { texts, bound: BTreeMap::new(), depth: 0 }
    }
}

/// A piece as it is read; the closures are told by the `|` characters once it is whole.
#[derive(Default)]
struct Building {
    piece: Piece,
    pipes: u64,
}

impl Building {
    fn finish(mut self) -> Piece {
        self.piece.own.closures = self.piece.own.closures.saturating_add(self.pipes.div_ceil(2));
        self.piece
    }
}

/// An integer literal without a suffix, whose type the inference has to settle.
pub(super) fn is_untyped_integer(token: &SyntaxToken) -> bool {
    ast::IntNumber::cast(token.clone()).is_some_and(|number| number.suffix().is_none())
}

/// What the token tree `tree` writes.
pub(super) fn piece(tree: &SyntaxNode, found: &mut Found<'_>) -> Piece {
    let mut building = Building::default();
    read(tree, found, &mut building);
    building.finish()
}

/// Adds the arms of the definition of `name`, whose token trees are `trees`: a matcher and a
/// transcriber, or one tree that holds such pairs.
pub(super) fn define(name: String, trees: &[SyntaxNode], found: &mut Found<'_>) {
    let pairs: Vec<SyntaxNode> = match trees {
        [only] => only.children().filter(|child| child.kind() == SyntaxKind::TOKEN_TREE).collect(),
        _ => trees.to_vec(),
    };
    let arms: Vec<Piece> = pairs.as_chunks::<2>().0.iter().map(|[matcher, transcriber]| arm(matcher, transcriber, found.texts)).collect();
    found.texts.macros.entry(name).or_default().extend(arms);
}

fn arm(matcher: &SyntaxNode, transcriber: &SyntaxNode, texts: &mut Texts) -> Piece {
    let mut found = Found::of(texts);
    bind(matcher, 0, &mut found.bound);
    piece(transcriber, &mut found)
}

/// The tokens and trees of `tree` that are not trivia.
fn significant(tree: &SyntaxNode) -> Vec<SyntaxElement> {
    tree.children_with_tokens().filter(|element| !element.kind().is_trivia()).collect()
}

fn token_at(elements: &[SyntaxElement], at: usize) -> Option<&SyntaxToken> {
    elements.get(at).and_then(SyntaxElement::as_token)
}

fn tree_at(elements: &[SyntaxElement], at: usize) -> Option<&SyntaxNode> {
    elements.get(at).and_then(SyntaxElement::as_node)
}

fn is(elements: &[SyntaxElement], at: usize, kind: SyntaxKind) -> bool {
    elements.get(at).is_some_and(|element| element.kind() == kind)
}

/// How many elements the separator and operator of a repetition take at `at`, and whether it can
/// run more than once.
fn repetition(elements: &[SyntaxElement], at: usize) -> (usize, bool) {
    let operator = |at: usize| token_at(elements, at).map(SyntaxToken::kind).filter(|kind| matches!(kind, SyntaxKind::STAR | SyntaxKind::PLUS | SyntaxKind::QUESTION));
    if let Some(kind) = operator(at) {
        return (1, kind != SyntaxKind::QUESTION);
    }
    let after = (at + 1..elements.len()).find(|&at| operator(at).is_some());
    (after.map_or(0, |found| found + 1 - at), true)
}

/// The metavariables that the matcher `tree`, `depth` repetitions deep, binds.
fn bind(tree: &SyntaxNode, depth: u32, bound: &mut BTreeMap<String, u32>) {
    let elements = significant(tree);
    let mut at = 0;
    while at < elements.len() {
        if is(&elements, at, SyntaxKind::DOLLAR)
            && let Some(inner) = tree_at(&elements, at + 1)
        {
            let (taken, repeats) = repetition(&elements, at + 2);
            bind(inner, depth + u32::from(repeats), bound);
            at += 2 + taken;
            continue;
        }
        if is(&elements, at, SyntaxKind::DOLLAR)
            && let Some(name) = token_at(&elements, at + 1)
        {
            bound.insert(name.text().to_owned(), depth);
        } else if let Some(inner) = tree_at(&elements, at) {
            bind(inner, depth, bound);
        }
        at += 1;
    }
}

/// Adds what `tree` writes to `building`.
fn read(tree: &SyntaxNode, found: &mut Found<'_>, building: &mut Building) {
    let elements = significant(tree);
    let mut at = 0;
    while at < elements.len() {
        at += step(&elements, at, found, building);
    }
}

/// Reads what starts at `at` and gives how many elements it takes.
fn step(elements: &[SyntaxElement], at: usize, found: &mut Found<'_>, building: &mut Building) -> usize {
    match &elements[at] {
        NodeOrToken::Node(inner) => {
            read(inner, found, building);
            1
        }
        NodeOrToken::Token(token) => {
            building.piece.own.tokens = building.piece.own.tokens.saturating_add(1);
            building.piece.own.closures = building.piece.own.closures.saturating_add(u64::from(starts_a_coroutine(token.text())));
            match token.kind() {
                SyntaxKind::DOLLAR => metavariable(elements, at, found, building),
                SyntaxKind::IDENT => named(elements, at, found, building),
                _ if token.text() == "macro" => macro_item(elements, at, found),
                _ if OPERATOR_CHARACTERS.contains(token.text()) => operators(elements, at, building),
                _ => {
                    building.piece.own.ints = building.piece.own.ints.saturating_add(u64::from(is_untyped_integer(token)));
                    1
                }
            }
        }
    }
}

/// What one run of a repetition writes: its tree and, between runs, its separator.
fn group(tree: &SyntaxNode, separator: &[SyntaxElement], found: &mut Found<'_>) -> Piece {
    let mut building = Building::default();
    read(tree, found, &mut building);
    let mut at = 0;
    while at < separator.len() {
        at += step(separator, at, found, &mut building);
    }
    building.finish()
}

/// `$name`, `$( .. ) sep *` or `$name!( .. )`.
fn metavariable(elements: &[SyntaxElement], at: usize, found: &mut Found<'_>, building: &mut Building) -> usize {
    if let Some(inner) = tree_at(elements, at + 1) {
        let (taken, repeats) = repetition(elements, at + 2);
        if repeats {
            found.depth += 1;
            let separator = &elements[at + 2..(at + 1 + taken).max(at + 2)];
            building.piece.groups.push(group(inner, separator, found));
            found.depth -= 1;
        } else {
            read(inner, found, building);
        }
        return 2 + taken;
    }
    let Some(name) = token_at(elements, at + 1).filter(|name| name.text() != "crate") else { return 1 };
    if is(elements, at + 2, SyntaxKind::BANG)
        && let Some(inner) = tree_at(elements, at + METAVARIABLE_CALL - 1)
    {
        let args = piece(inner, found);
        building.piece.calls.push(Call { name: String::new(), args });
        return METAVARIABLE_CALL;
    }
    let extra = found.depth.saturating_sub(found.bound.get(name.text()).copied().unwrap_or_default());
    let uses = building.piece.vars.entry(extra).or_default();
    *uses = uses.saturating_add(1);
    2
}

/// An identifier: the start of a macro call, of a `macro_rules!` definition, or just a name.
fn named(elements: &[SyntaxElement], at: usize, found: &mut Found<'_>, building: &mut Building) -> usize {
    let Some(name) = token_at(elements, at).map(|token| token.text().trim_start_matches("r#").to_owned()) else { return 1 };
    if !is(elements, at + 1, SyntaxKind::BANG) {
        return 1;
    }
    if name == "macro_rules" {
        return rules(elements, at, found);
    }
    let Some(inner) = tree_at(elements, at + CALL - 1) else { return 1 };
    let args = piece(inner, found);
    building.piece.calls.push(Call { name, args });
    CALL
}

/// `macro_rules! name { .. }` written inside a token tree.
fn rules(elements: &[SyntaxElement], at: usize, found: &mut Found<'_>) -> usize {
    if is(elements, at + 2, SyntaxKind::DOLLAR)
        && let Some(body) = tree_at(elements, at + DYNAMIC_RULES - 1)
    {
        found.texts.dynamic_names = true;
        define(String::new(), std::slice::from_ref(body), found);
        return DYNAMIC_RULES;
    }
    let (Some(name), Some(body)) = (token_at(elements, at + RULES - 2), tree_at(elements, at + RULES - 1)) else { return 1 };
    define(name.text().to_owned(), std::slice::from_ref(body), found);
    RULES
}

/// `macro name(..) { .. }` or `macro name { .. }` written inside a token tree.
fn macro_item(elements: &[SyntaxElement], at: usize, found: &mut Found<'_>) -> usize {
    let dynamic = is(elements, at + 1, SyntaxKind::DOLLAR);
    let name_at = at + 1 + usize::from(dynamic);
    let trees: Vec<SyntaxNode> = [name_at + 1, name_at + 2].into_iter().map_while(|at| tree_at(elements, at).cloned()).collect();
    let Some(name) = token_at(elements, name_at).filter(|_| !trees.is_empty()) else { return 1 };
    found.texts.dynamic_names |= dynamic;
    define(name.text().to_owned(), &trees, found);
    name_at + 1 + trees.len() - at
}

/// The operators written by the punctuation that starts at `at` without a space between.
fn operators(elements: &[SyntaxElement], at: usize, building: &mut Building) -> usize {
    let mut run = String::new();
    let mut taken = 0;
    let mut end = None;
    while let Some(token) = token_at(elements, at + taken)
        && OPERATOR_CHARACTERS.contains(token.text())
        && end.is_none_or(|end| token.text_range().start() == end)
    {
        run.push_str(token.text());
        end = Some(token.text_range().end());
        taken += 1;
    }
    building.piece.own.tokens = building.piece.own.tokens.saturating_add(taken.saturating_sub(1) as u64);
    building.pipes = building.pipes.saturating_add(run.matches('|').count() as u64);
    building.piece.own.ops = building.piece.own.ops.saturating_add(count(&run));
    taken.max(1)
}

/// The operations of a run of operator characters.
fn count(mut run: &str) -> u64 {
    let mut found = 0;
    while !run.is_empty() {
        let written = THREE.iter().chain(&TWO).find(|operator| run.starts_with(**operator)).map_or(&run[..1], |operator| *operator);
        found += u64::from(!matches!(written, "=" | "=>" | "->"));
        run = &run[written.len()..];
    }
    found
}
