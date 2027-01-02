//! Valid Rust that tree-sitter-rust 0.24 rejects, as repairs of the shared loop
//! ([`ward_frontend_core::infrastructure::repair`]), and where a file that does not parse breaks. What it
//! reads wrongly without an error is rewritten before the first parse (see
//! [`readable`](super::readable)).
//!
//! tree-sitter reads no tuple-struct field by its index in a struct pattern (`S { 0: x }`), so the
//! first digit of such an index is written as a letter, which makes it a field name. It has no
//! place for an outer attribute on a struct-pattern field, a closure parameter or an expression
//! outside a statement or a list, it reads `dyn 'a + T` with a lifetime first as an error, and it
//! does not know the `safe` qualifier of Rust 2024.

use super::lexer::{Lexeme, lex};
use super::readable::{
    break_value, extern_block_members, extern_type_visibility, may_jump, primitive_macro, return_value,
};
use ward_frontend_core::infrastructure::repair::{self, Edit, Failure, Grammar, Lists, ParseText, Repair, RepairExample, Tokens};
use std::hash::{DefaultHasher, Hash, Hasher};
use std::ops::Range;
use tree_sitter::{Language, Node, Parser, Tree};

/// The qualifier of an extern block item that the parser does not know.
const SAFE: &str = "safe";

/// The position that stands for a parse with no failure.
const NO_FAILURE: usize = usize::MAX;

/// The name of the repair whose ranges are the hidden attributes.
const OUTER_ATTRIBUTE: &str = "outer-attribute";

/// The tokens before and after a token that its sign holds.
const SIGN_AROUND: usize = 2;

/// The tree of a file and the outer attributes that tree-sitter does not see: their bytes are
/// blank in the text it parsed.
pub(super) struct Parsed {
    pub(super) tree: Tree,
    pub(super) hidden: Vec<Range<usize>>,
    /// The byte of the first token that does not parse, [`NO_FAILURE`] when all of it does.
    pub(super) failure: usize,
}

/// What tree-sitter-rust reads wrongly without an error.
const REWRITES: [Repair<View>; 2] = [
    Repair {
        name: "break-value",
        example: "fn f(x: u8, y: u8) -> u8 { loop { break (x).min(y); } }",
        edits: break_value,
    },
    Repair {
        name: "return-value",
        example: "fn f() -> impl Fn() -> u8 { return || 1; }",
        edits: return_value,
    },
];

/// What tree-sitter-rust rejects.
const REPAIRS: [Repair<View>; 6] = [
    Repair {
        name: OUTER_ATTRIBUTE,
        example: "fn f() { let c = |#[allow(unused)] a: u8| 0; }",
        edits: outer_attribute,
    },
    Repair { name: "dyn-lifetime-first", example: "type A<'a> = Box<dyn 'a + Send>;", edits: dyn_lifetime },
    Repair { name: "safe-item", example: "unsafe extern \"C\" { pub safe fn f(); }", edits: safe_item },
    Repair { name: "index-field", example: "fn f(s: S) { let S { 0: x, .. } = s; }", edits: index_field },
    Repair {
        name: "extern-type-visibility",
        example: "extern \"C\" { pub type T; }",
        edits: extern_type_visibility,
    },
    Repair { name: "primitive-macro", example: "fn f() { let a = u8![1]; }", edits: primitive_macro },
];

/// The two lists of Rust.
const LISTS: Lists<'static, View> = Lists { rewrites: &REWRITES, repairs: &REPAIRS };

/// The tokens of a text, as the repairs read them.
pub(super) struct View {
    pub(super) text: String,
    pub(super) tokens: Vec<Lexeme>,
    /// For each token, whether it stands directly in an extern block.
    externs: Vec<bool>,
}

impl View {
    pub(super) fn of(text: &str) -> Self {
        let tokens = lex(text).tokens;
        let externs = extern_block_members(&tokens);
        Self { text: text.to_owned(), tokens, externs }
    }

    /// Whether token `i` stands directly in an extern block.
    pub(super) fn in_extern_block(&self, i: usize) -> bool {
        self.externs[i]
    }
}

impl Tokens for View {
    fn count(&self) -> usize {
        self.tokens.len()
    }

    fn start(&self, index: usize) -> usize {
        self.tokens[index].start
    }

    /// The kind of the token and of its neighbours, and its word when it is a name, as `safe` is.
    fn sign(&self, index: usize) -> u64 {
        let mut hash = DefaultHasher::new();
        let token = &self.tokens[index];
        (token.kind == "IDENTIFIER").then(|| &self.text[token.start..token.end]).hash(&mut hash);
        let from = index.saturating_sub(SIGN_AROUND);
        for neighbour in self.tokens.iter().take(index + SIGN_AROUND + 1).skip(from) {
            neighbour.kind.hash(&mut hash);
        }
        hash.finish()
    }
}

/// Rust on the repair loop.
struct Rust;

impl Grammar for Rust {
    type Tokens = View;

    fn name(&self) -> &'static str {
        "rust"
    }

    fn language(&self) -> Language {
        tree_sitter_rust::LANGUAGE.into()
    }

    fn lex(&self, text: &str) -> View {
        View::of(text)
    }

    fn may_rewrite(&self, text: &str) -> bool {
        may_jump(text)
    }

    fn failure(&self, _: &mut Parser, tree: &Tree, tokens: &View, parsed: &ParseText) -> Option<Failure> {
        let root = tree.root_node();
        let error = first_error(root)?;
        let rejected = first_unaccepted(root, &tokens.tokens, parsed.text.as_bytes());
        Some(Failure { start: error.start_byte(), end: error.end_byte(), rejected })
    }
}

/// The tree-sitter tree of `text`, rewritten where tree-sitter-rust cannot read valid Rust.
pub(super) fn parse(text: &str) -> Option<Parsed> {
    // tree-sitter lexers stop at a NUL byte; U+0001 lexes the same inside strings and comments.
    let repaired = repair::parse(&Rust, &LISTS, text.replace('\0', "\u{1}"))?;
    let mut hidden: Vec<Range<usize>> = repaired
        .applied
        .into_iter()
        .filter(|applied| applied.name == OUTER_ATTRIBUTE)
        .flat_map(|applied| applied.edits.into_iter().map(|edit| edit.range))
        .collect();
    hidden.sort_by_key(|range| range.start);
    let failure = repaired.failure.map_or(NO_FAILURE, |failure| failure.rejected);
    Some(Parsed { tree: repaired.tree, hidden, failure })
}

/// The examples of the repairs of Rust.
pub(crate) fn repair_examples() -> Vec<RepairExample> {
    REWRITES
        .iter()
        .chain(&REPAIRS)
        .map(|repair| RepairExample { language: Rust.name(), repair: repair.name, text: repair.example })
        .collect()
}

/// The outer attribute that opens at token `i`, blanked.
fn outer_attribute(view: &View, i: usize) -> Vec<Edit> {
    if view.tokens[i].kind != "'#'" {
        return Vec::new();
    }
    attribute_at(&view.tokens, i).map(|range| blank_edit(&view.text, range)).into_iter().collect()
}

/// The lifetime of `dyn 'a + T` at token `i`, read as a type name (`'a` as `La`); the shape pass
/// takes the token from the original text.
fn dyn_lifetime(view: &View, i: usize) -> Vec<Edit> {
    if view.tokens[i].kind != "'dyn'" {
        return Vec::new();
    }
    dyn_lifetime_at(&view.tokens, i)
        .map(|range| Edit { range: range.start..range.start + 1, replacement: "L".to_owned() })
        .into_iter()
        .collect()
}

/// The `safe` qualifier of an extern block item at token `i`, blanked.
fn safe_item(view: &View, i: usize) -> Vec<Edit> {
    let token = &view.tokens[i];
    let item = view.tokens.get(i + 1).is_some_and(|t| matches!(t.kind.as_str(), "'fn'" | "'static'"));
    if !item || &view.text[token.start..token.end] != SAFE {
        return Vec::new();
    }
    vec![blank_edit(&view.text, token.start..token.end)]
}

/// The integer that names a field at token `i`, after `{`, `,` or an attribute and before `:`,
/// written as a name of the same length. The shape pass takes the token from the original text.
fn index_field(view: &View, i: usize) -> Vec<Edit> {
    let kind = |at: usize| view.tokens.get(at).map(|t| t.kind.as_str());
    let index = &view.tokens[i];
    let named = i > 0 && kind(i - 1).is_some_and(|k| BEFORE_FIELD.contains(&k)) && kind(i + 1) == Some("':'");
    if !named || index.kind != "INTEGER_LITERAL" {
        return Vec::new();
    }
    vec![Edit { range: index.start..index.start + 1, replacement: "f".to_owned() }]
}

/// The bytes of the outer attribute that opens at token `i`.
fn attribute_at(tokens: &[Lexeme], i: usize) -> Option<Range<usize>> {
    if tokens.get(i + 1)?.kind != "'['" {
        return None;
    }
    let mut depth = 0_usize;
    for token in &tokens[i + 1..] {
        match token.kind.as_str() {
            "'['" => depth += 1,
            "']'" => {
                depth -= 1;
                if depth == 0 {
                    return Some(tokens[i].start..token.end);
                }
            }
            _ => {}
        }
    }
    None
}

/// The bytes of the lifetime of `dyn 'a +` at token `i`.
fn dyn_lifetime_at(tokens: &[Lexeme], i: usize) -> Option<Range<usize>> {
    let lifetime = tokens.get(i + 1)?;
    let named = lifetime.kind.starts_with("''") || lifetime.kind == "LIFETIME_OR_LABEL";
    (named && tokens.get(i + 2)?.kind == "'+'").then_some(lifetime.start..lifetime.end)
}

/// Blanks bytes with spaces, keeping line breaks.
fn blank(bytes: &mut [u8]) {
    for b in bytes {
        if *b != b'\n' && *b != b'\r' {
            *b = b' ';
        }
    }
}

/// The bytes of `range` blanked, keeping line breaks.
pub(super) fn blank_edit(text: &str, range: Range<usize>) -> Edit {
    let mut bytes = text.as_bytes()[range.clone()].to_vec();
    blank(&mut bytes);
    Edit { range, replacement: String::from_utf8(bytes).unwrap_or_default() }
}

/// `text` with only the bytes of `keep` left, every other byte blank: the attribute alone, at
/// its own offsets.
pub(super) fn only(text: &str, keep: &Range<usize>) -> String {
    let mut bytes = text.as_bytes().to_vec();
    blank(&mut bytes[..keep.start]);
    blank(&mut bytes[keep.end..]);
    String::from_utf8(bytes).unwrap_or_default()
}

/// The tree of one outer attribute at its own offsets in a text of the length of the file.
pub(super) fn attribute_tree(text: &str, range: &Range<usize>) -> Option<Tree> {
    let mut parser = Parser::new();
    parser.set_language(&tree_sitter_rust::LANGUAGE.into()).ok()?;
    let tree = parser.parse(only(&text.replace('\0', "\u{1}"), range), None)?;
    (!tree.root_node().has_error()).then_some(tree)
}

/// The kinds of the tokens that can stand before the name of a struct field.
const BEFORE_FIELD: [&str; 3] = ["'{'", "','", "']'"];

/// The first `ERROR` or `MISSING` node of a tree.
pub(super) fn first_error(node: Node) -> Option<Node> {
    if node.is_error() || node.is_missing() {
        return Some(node);
    }
    let mut cursor = node.walk();
    node.children(&mut cursor)
        .collect::<Vec<_>>()
        .into_iter()
        .filter(Node::has_error)
        .find_map(first_error)
}

/// The kinds of the containers whose children are statements or items.
const SEQUENCES: [&str; 4] = ["block", "source_file", "declaration_list", "match_block"];

/// The kinds of a leaf that opens a statement, an item or a pattern.
const OPENERS: [&str; 21] = [
    "let", "fn", "struct", "enum", "trait", "impl", "mod", "use", "const", "static", "type", "if",
    "match", "while", "for", "loop", "return", "unsafe", "pub", "identifier", "type_identifier",
];

/// The byte of the first token that a tree with an error does not accept.
///
/// A `MISSING` node and an `ERROR` that holds skipped tokens start at the token. An `ERROR` that
/// holds the valid start of a statement, popped by tree-sitter before it resumed, ends before
/// the token it could not read: that is the next token of `text`, or the end of the file.
pub(super) fn first_unaccepted(root: Node, tokens: &[Lexeme], text: &[u8]) -> usize {
    let Some(error) = first_error(root) else {
        return NO_FAILURE;
    };
    if !wraps_valid_start(error) {
        return error.start_byte();
    }
    let end = error.end_byte();
    // A token of an attribute that was blanked is not in the text tree-sitter read.
    tokens[tokens.partition_point(|t| t.start < end)..]
        .iter()
        .find(|t| text.get(t.start).is_some_and(|b| *b != b' '))
        .map_or(text.len(), |t| t.start)
}

/// Whether `error` is a statement or item start that parsed until the token after it.
fn wraps_valid_start(error: Node) -> bool {
    error.is_error()
        && error.parent().is_some_and(|p| SEQUENCES.contains(&p.kind()))
        && leaves(error) >= 2
        && first_leaf(error).is_some_and(|l| OPENERS.contains(&l.kind()))
}

fn leaves(node: Node) -> usize {
    if node.child_count() == 0 {
        return 1;
    }
    let mut cursor = node.walk();
    node.children(&mut cursor).map(leaves).sum()
}

fn first_leaf(node: Node) -> Option<Node> {
    let mut cursor = node.walk();
    let first = node.children(&mut cursor).next();
    match first {
        Some(child) => first_leaf(child),
        None => Some(node),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ward_frontend_core::infrastructure::repair::checks::{Read, faults, outline};

    fn read(text: &str, lists: &Lists<View>) -> Read {
        let repaired = repair::parse(&Rust, lists, text.to_owned()).expect("parses");
        Read {
            tree: outline(repaired.tree.root_node()),
            failed: repaired.failure.is_some(),
            applied: repaired.applied.iter().map(|applied| applied.name).collect(),
        }
    }

    #[test]
    fn every_repair_of_rust_has_an_example_that_needs_it() {
        assert_eq!(faults(Rust.name(), &LISTS, read), Vec::<String>::new());
    }

    #[test]
    fn many_places_of_every_repair_are_read_in_one_file() {
        let item = |n: usize| {
            format!(
                "fn a{n}() {{ let c = |#[x] a: u8| 0; let b = u8![1]; let S {{ 0: y, .. }} = s; }}\n\
                 type A{n}<'a> = Box<dyn 'a + Send>;\n\
                 unsafe extern \"C\" {{ pub safe fn f{n}(); pub type T{n}; }}\n"
            )
        };
        let text: String = (0..60).map(item).collect();
        let parsed = parse(&text).expect("parses");
        assert_eq!(parsed.failure, NO_FAILURE);
        assert_eq!(parsed.hidden.len(), 60);
    }

    #[test]
    fn a_broken_file_reports_the_error_and_not_a_form_before_it() {
        let (form, broken) = ("fn f() { let c = |#[x] a: u8| 0; }\n", "fn g() { let = ; }\n");
        let alone = parse(broken).expect("parses").failure;
        let parsed = parse(&format!("{form}{broken}")).expect("parses");
        assert_eq!(parsed.failure, form.len() + alone);
    }
}
