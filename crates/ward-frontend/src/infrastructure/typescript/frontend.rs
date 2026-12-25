//! The TypeScript and JavaScript `LanguageFrontend`s: parse with tree-sitter, shape the tree,
//! report a broken file once.

use super::builder::{B, Dialect};
use super::classes::accessor_gap;
use super::flow;
use super::line_break_repairs::{insert_semicolons, join_default_exports, plain_line_ends};
use super::module_repairs::{is_word, mask_module_syntax, strip_word, words};
use super::names::{code_view, hide_static_index, mask_names, separate_generic_signature};
use super::node::Comment;
use super::tagged_template::{mask_template_escapes, mask_type_arguments};
use crate::infrastructure::rebuilt::{at_start, finished, place_comments};
use crate::infrastructure::syntax_error::{parse_result, position};
use crate::infrastructure::source::{Budget, Shaped, Src, counted};
use std::cell::RefCell;
use std::collections::HashSet;
use tree_sitter::{Language, Node, Parser};
use ward_analysis_api::domain::ir::{SourceUnit, Span, SyntaxNode};
use ward_analysis_api::domain::port::{LanguageFrontend, NodeCount, ParseResult};

/// The `type` of `export type *`, and the variance modifiers of a type parameter.
const TYPE_KEYWORD: &str = "type";
const IN_MODIFIER: &str = "in";
const OUT_MODIFIER: &str = "out";
/// The children of a type parameter list of one parameter: `<`, the parameter and `>`.
const SINGLE_PARAMETER_LIST_CHILDREN: u32 = 3;

/// Parses TypeScript with tree-sitter-typescript (TSX for `.tsx` units) and rebuilds the
/// `TypeScriptParser.g4` tree.
///
/// A file whose tree-sitter tree has an `ERROR` or `MISSING` node gets one syntax finding and an
/// empty tree, so no rule runs on it.
#[derive(Debug, Clone, Copy, Default)]
pub struct TypeScriptFrontend;

/// Parses JavaScript, JSX included, with tree-sitter-javascript and rebuilds the
/// `JavaScriptParser.g4` tree.
#[derive(Debug, Clone, Copy, Default)]
pub struct JavaScriptFrontend;

impl TypeScriptFrontend {
    /// The shaped tree of `text`, or the place of the first syntax error. `jsx` selects TSX.
    ///
    /// # Errors
    /// Returns the 1-based line and column of the first `ERROR` or `MISSING` node.
    pub fn shape_text(text: &str, jsx: bool) -> Result<SyntaxNode, (usize, usize)> {
        let shaped = Self::shape_within(text, jsx, u64::MAX, false)?;
        Ok(shaped.0.unwrap_or_else(|| SyntaxNode::leaf("program", Span::NOWHERE)))
    }

    /// The shaped tree of `text`, or none when it has more than `max_nodes` nodes: the builder
    /// stops there and drops what it built.
    fn shape_within(text: &str, jsx: bool, max_nodes: u64, counting: bool) -> Result<Shaped, (usize, usize)> {
        let language: Language = if jsx {
            tree_sitter_typescript::LANGUAGE_TSX.into()
        } else {
            tree_sitter_typescript::LANGUAGE_TYPESCRIPT.into()
        };
        let tagged = join_default_exports(&mask_type_arguments(text), &language);
        let plain = shape_with(text, &tagged, &language, Dialect::TypeScript, max_nodes, counting);
        if plain.is_ok() {
            return plain;
        }
        // The repairs of names and line ends change more of a file, so they only run on one that
        // the repairs of types leave broken.
        let types = repair_types(&mask_variance_modifiers(&tagged));
        let tagged = plain_line_ends(&tagged);
        // From the text with the repairs of types: in TSX, the type arguments they repair would
        // turn the code after them into the text of an element.
        let code = code_view(&repair_types(&mask_variance_modifiers(&tagged)), &language);
        let named = mask_module_syntax(&mask_variance_modifiers(&hide_static_index(&mask_names(&tagged, &code), &code)), &code);
        let named = insert_semicolons(&mask_rare_types(&named, &code), &code);
        let repaired = repair_types(&separate_generic_signature(&named, &code));
        // The statement-fragment repair turns each `name (args) {` line into a call and a block,
        // which breaks the methods of a whole file, so it is tried last.
        for candidate in [types, repaired.clone(), separate_call_from_block(&repaired)] {
            let masked = if jsx { flow::repair_jsx_ampersands(&candidate) } else { candidate };
            if masked != text
                && let Ok(shaped) = shape_with(text, &masked, &language, Dialect::TypeScript, max_nodes, counting)
            {
                return Ok(shaped);
            }
        }
        plain
    }
}

/// The repairs of imports and exports of types and of template escapes.
fn repair_types(text: &str) -> String {
    mask_template_escapes(&mask_generic_import_type(&mask_type_query_import(&mask_export_type_star(text))))
}

/// Returns the text with the space before the `{` of each line that is only `name (args) {` turned
/// into a `;`: the ANTLR grammar reads such a line, a method cut out of its class in a code
/// fragment, as a call statement with an empty `eos` followed by a block, which tree-sitter
/// rejects. The builder ignores the `;` (see `is_semicolon`) and `collect` drops its leaf.
fn separate_call_from_block(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for line in text.split_inclusive('\n') {
        let body = line.trim_end();
        match call_then_block(body) {
            Some(space) => {
                out.push_str(&line[..space]);
                out.push(';');
                out.push_str(&line[space + 1..]);
            }
            None => out.push_str(line),
        }
    }
    out
}

/// The offset of the space before the final `{` of `line` when it is `name (args) {`.
fn call_then_block(line: &str) -> Option<usize> {
    let head = line.strip_suffix('{')?;
    let call = head.trim_end();
    if !head.ends_with([' ', '\t']) || !call.ends_with(')') {
        return None;
    }
    let open = call.find('(')?;
    let name = call[..open].trim();
    let arguments = &call[open + 1..call.len() - 1];
    let named = name.chars().next().is_some_and(|c| c.is_alphabetic() || c == '_' || c == '$')
        && name.chars().all(|c| c.is_alphanumeric() || c == '_' || c == '$');
    let statement = ["if", "for", "while", "switch", "catch", "with"].contains(&name);
    (named && !statement && !arguments.contains(['(', ')'])).then_some(head.len() - 1)
}

/// Returns the text with the `type` of each `export type *` overwritten by spaces:
/// tree-sitter-typescript 0.23 does not parse it, while the ANTLR grammar reads a
/// `typeOnlyModifier`. Every byte offset stays; the builder reads the word from the original text.
fn mask_export_type_star(text: &str) -> String {
    let mut out = text.to_owned();
    for (at, _) in text.match_indices(TYPE_KEYWORD) {
        let before = text[..at].trim_end();
        let after = text[at + TYPE_KEYWORD.len()..].trim_start();
        let word_before = before.strip_suffix("export").is_some_and(|rest| {
            rest.chars()
                .last()
                .is_none_or(|c| !(c.is_alphanumeric() || c == '_' || c == '$'))
        });
        if word_before && before.len() < at && after.starts_with('*') {
            out.replace_range(at..at + TYPE_KEYWORD.len(), &" ".repeat(TYPE_KEYWORD.len()));
        }
    }
    out
}

/// Returns the text with each variance modifier (`in`, `out`) of a type parameter overwritten by
/// spaces: tree-sitter-typescript 0.23 has no variance modifiers. The word stands after `<`, `,` or
/// another modifier and before a name, as in `interface Box<in out T>`. Every byte offset stays; the
/// builder reads the words from the original text (see `type_parameter`).
fn mask_variance_modifiers(text: &str) -> String {
    let mut out = text.as_bytes().to_vec();
    let bytes = text.as_bytes();
    let word = |c: u8| c.is_ascii_alphanumeric() || c == b'_' || c == b'$';
    for (at, _) in text.match_indices(IN_MODIFIER).chain(text.match_indices(OUT_MODIFIER)) {
        let end = at + if text[at..].starts_with(OUT_MODIFIER) { OUT_MODIFIER.len() } else { IN_MODIFIER.len() };
        let after = &text[end..];
        let spaced = after.starts_with(|c: char| c.is_ascii_whitespace());
        let named = after.trim_start().starts_with(|c: char| c.is_alphabetic() || c == '_' || c == '$');
        let separated = bytes.get(at.wrapping_sub(1)).is_none_or(|c| !word(*c));
        let head = code_before(&text[..at]);
        let opens = match head.as_bytes().last() {
            Some(b'<' | b',') => true,
            Some(c) => c.is_ascii_alphabetic() && is_variance_word(head),
            None => false,
        };
        if spaced && named && separated && opens {
            out[at..end].fill(b' ');
        }
    }
    String::from_utf8(out).unwrap_or_else(|_| text.to_owned())
}

/// `head` without the blanks and block comments at its end.
fn code_before(head: &str) -> &str {
    let mut head = head.trim_end();
    while let Some(open) = head.strip_suffix("*/").and_then(|body| body.rfind("/*")) {
        head = head[..open].trim_end();
    }
    head
}

/// Whether `head` ends with modifiers of a type parameter (`const`, `in`, `out`) that follow `<` or
/// `,`.
fn is_variance_word(head: &str) -> bool {
    let mut head = head;
    while let Some(rest) = ["const", IN_MODIFIER, OUT_MODIFIER].iter().find_map(|word| strip_word(head, word)) {
        head = code_before(rest);
    }
    head.ends_with(['<', ','])
}

/// Returns the text with the `type` of `import type a = b.c` and the `abstract` of
/// `export default abstract class {` overwritten by spaces, and with the `<` of `a as bigint < b`
/// as a `>`: tree-sitter-typescript 0.23 reads none of them. The builder reads the words and the
/// sign from the original text.
fn mask_rare_types(text: &str, code: &str) -> String {
    let mut out = text.as_bytes().to_vec();
    for (at, word) in words(code, TYPE_KEYWORD) {
        let alias = code[at + word.len()..].trim_start().trim_start_matches(is_word).trim_start();
        let named = !code[at + word.len()..].trim_start().starts_with('=');
        let value = alias.strip_prefix('=').map(str::trim_start);
        if strip_word(code[..at].trim_end(), "import").is_some() && named && value.is_some_and(|name| !name.starts_with("require")) {
            out[at..at + word.len()].fill(b' ');
        }
    }
    for (at, word) in words(code, "abstract") {
        let after_class = code[at + word.len()..].trim_start().strip_prefix("class").map(str::trim_start);
        let unnamed = after_class.is_some_and(|rest| rest.starts_with('{') || rest.starts_with("extends ") || rest.starts_with("implements "));
        if unnamed && strip_word(code[..at].trim_end(), "default").is_some() {
            out[at..at + word.len()].fill(b' ');
        }
    }
    for (at, word) in words(code, "bigint") {
        let rest = code[at + word.len()..].trim_start();
        let asserted = ["as", "satisfies"].iter().any(|operator| strip_word(code[..at].trim_end(), operator).is_some());
        if asserted && rest.starts_with('<') {
            let sign = code.len() - rest.len();
            let length = rest.len() - rest.trim_start_matches('<').len();
            out[sign..sign + length].fill(b'>');
        }
    }
    String::from_utf8(out).unwrap_or_else(|_| text.to_owned())
}

/// What tree-sitter reads in place of the `import` of `typeof import(`: a name of the same length.
const IMPORT_AS_NAME: &str = "_mport";

/// Returns the text with the `import` of each `typeof import(` overwritten by a name: as a type
/// argument of a call (`f<typeof import("m")>()`) tree-sitter-typescript 0.23 reads `<` as a
/// comparison and fails, while it reads `typeof name("m")` as a type query. The builder reads
/// `import` from the original text (see `import_type_parts`), so the tree is the ANTLR `importType`.
fn mask_type_query_import(text: &str) -> String {
    let mut out = text.to_owned();
    for (at, _) in text.match_indices("import") {
        let before = text[..at].trim_end();
        let after = text[at + IMPORT_AS_NAME.len()..].trim_start();
        let typeof_before = before.strip_suffix("typeof").is_some_and(|rest| {
            rest.chars().last().is_none_or(|c| !(c.is_alphanumeric() || c == '_' || c == '$'))
        });
        if typeof_before && before.len() < at && after.starts_with('(') {
            out.replace_range(at..at + IMPORT_AS_NAME.len(), IMPORT_AS_NAME);
        }
    }
    out
}

/// Returns the text with each `import("m")` that a dotted name and `<`, `[`, `)`, `|` or `&`
/// follow, or that `[]` or `["name"]` follows, overwritten by `_` bytes: tree-sitter-typescript 0.23 reads `import("m").Shape` as a type
/// but fails on the type arguments or the array suffix after it, while it reads `_______.Shape<string>`
/// as a generic type and `_______.Shape[]` as an array type. The builder reads
/// `import`, the parentheses and the string from the original text (see `masked_import_type`).
fn mask_generic_import_type(text: &str) -> String {
    let mut out = text.as_bytes().to_vec();
    for (at, _) in text.match_indices("import") {
        let word_before = text[..at].chars().last().is_none_or(|c| !(c.is_alphanumeric() || c == '_' || c == '$' || c == '.'));
        if let Some(end) = word_before.then(|| import_call_end(text, at)).flatten()
            && generic_name_follows(&text[end..])
        {
            out[at..end].fill(b'_');
        }
    }
    String::from_utf8(out).unwrap_or_else(|_| text.to_owned())
}

/// The end of `import ( "m" )` at `at`: a string with no escape or line break, spaces allowed.
fn import_call_end(text: &str, at: usize) -> Option<usize> {
    let after_word = &text[at + "import".len()..];
    let open = after_word.trim_start_matches(' ').strip_prefix('(')?;
    let string = open.trim_start_matches(' ');
    let quote = string.chars().next().filter(|c| *c == '\'' || *c == '"')?;
    let body = &string[1..];
    let close = body.find([quote, '\\', '\n'])?;
    let rest = body[close..].strip_prefix(quote)?.trim_start_matches(' ').strip_prefix(')')?;
    Some(text.len() - rest.len())
}

/// Whether `rest` continues the type of an `import("m")`: one or more `.name` and then `<`, `[`,
/// `)`, `|` or `&`, or, after the call, a member `["name"]` or the array suffix `[]`. A property of the promise of
/// a runtime `import()` is only read to call it, as in `.then(`.
fn generic_name_follows(rest: &str) -> bool {
    let mut rest = rest;
    let mut names = 0;
    while let Some(after_dot) = rest.strip_prefix('.') {
        let name = after_dot.find(|c: char| !(c.is_alphanumeric() || c == '_' || c == '$')).unwrap_or(after_dot.len());
        if name == 0 {
            return false;
        }
        names += 1;
        rest = &after_dot[name..];
    }
    let rest = rest.trim_start();
    if names == 0 {
        let member = rest.strip_prefix('[').is_some_and(|key| key.trim_start().starts_with(['"', '\'']));
        return member || is_array_suffix(rest.strip_prefix(')').map_or(rest, str::trim_start));
    }
    rest.starts_with(['<', '[', ')']) || starts_type_operator(rest)
}

fn is_array_suffix(rest: &str) -> bool {
    rest.strip_prefix('[').is_some_and(|inside| inside.trim_start().starts_with(']'))
}

/// Whether `rest` starts with the `|` or `&` of a union or intersection type.
fn starts_type_operator(rest: &str) -> bool {
    ['|', '&'].iter().any(|&sign| rest.strip_prefix(sign).is_some_and(|tail| !tail.starts_with(sign)))
}

impl JavaScriptFrontend {
    /// The shaped tree of `text`, or the place of the first syntax error.
    ///
    /// It is read as the Java `JavaScriptSessions` reads it: a file marked `@flow` is parsed without its Flow type syntax,
    /// which keeps every position. A file without the pragma is parsed as written; only when that
    /// fails is it tried again without type syntax, and that tree is kept only if it has no syntax
    /// error.
    ///
    /// # Errors
    /// Returns the 1-based line and column of the first `ERROR` or `MISSING` node.
    pub fn shape_text(text: &str) -> Result<SyntaxNode, (usize, usize)> {
        let shaped = Self::shape_within(text, u64::MAX, false)?;
        Ok(shaped.0.unwrap_or_else(|| SyntaxNode::leaf("program", Span::NOWHERE)))
    }

    /// The shaped tree of `text`, or none when it has more than `max_nodes` nodes.
    fn shape_within(text: &str, max_nodes: u64, counting: bool) -> Result<Shaped, (usize, usize)> {
        if flow::marked(text) {
            return Self::shape_plain(&flow::strip_always(text), max_nodes, counting);
        }
        let plain = Self::shape_plain(text, max_nodes, counting);
        if plain.is_ok() {
            return plain;
        }
        let stripped = Self::shape_plain(&flow::strip_always(text), max_nodes, counting);
        if stripped.is_ok() { stripped } else { plain }
    }

    /// The shaped tree of `text`; when it fails, `text` is parsed again with the repairs of
    /// `flow::repair_for_tree_sitter` (JSX names that are keywords, TypeScript modifiers before a
    /// class field), and that tree is kept, shaped over `text`, only if it has no syntax error.
    fn shape_plain(text: &str, max_nodes: u64, counting: bool) -> Result<Shaped, (usize, usize)> {
        let language: Language = tree_sitter_javascript::LANGUAGE.into();
        let plain = shape_with(text, text, &language, Dialect::JavaScript, max_nodes, counting);
        if plain.is_ok() {
            return plain;
        }
        let fewest = mask_template_escapes(&flow::repair_for_tree_sitter(text));
        if fewest != text
            && let Ok(shaped) = shape_with(text, &fewest, &language, Dialect::JavaScript, max_nodes, counting)
        {
            return Ok(shaped);
        }
        // The repairs of rare forms read the tokens around a word, so they only run on a file that
        // the others leave broken.
        let spaced = plain_line_ends(text);
        for source in [spaced.clone(), flow::repair_rare_forms(&spaced)] {
            let repaired = flow::repair_for_tree_sitter(&source);
            let code = code_view(&repaired, &language);
            let named = mask_module_syntax(&mask_names(&repaired, &code), &code);
            let masked = mask_template_escapes(&insert_semicolons(&join_default_exports(&named, &language), &code));
            if masked != text
                && let Ok(shaped) = shape_with(text, &masked, &language, Dialect::JavaScript, max_nodes, counting)
            {
                return Ok(shaped);
            }
        }
        plain
    }
}

fn shape_with(
    text: &str,
    parse_text: &str,
    language: &Language,
    dialect: Dialect,
    max_nodes: u64,
    counting: bool,
) -> Result<Shaped, (usize, usize)> {
    let mut parser = Parser::new();
    if parser.set_language(language).is_err() {
        return Err((1, 1));
    }
    // tree-sitter lexers stop at a NUL byte; U+0001 lexes the same inside strings and comments.
    let parsed = parse_text.replace('\0', "\u{1}");
    let Some(mut tree) = parser.parse(&parsed, None) else {
        return Err((1, 1));
    };
    if let Some(completed) = first_error(tree.root_node(), text).and_then(|_| flow::parse_with_additions(&mut parser, &parsed))
        && first_error(completed.root_node(), text).is_none()
    {
        tree = completed;
    }
    let root = tree.root_node();
    if let Some(error) = first_error(root, text) {
        return Err(position(error, text));
    }
    let src = Src::within(text, Budget::of(max_nodes, counting));
    let mut leaves = Vec::new();
    let mut comments = Vec::new();
    collect(root, &mut leaves, &mut comments);
    comments.iter_mut().for_each(|(start, _)| *start = whole_comment(text, parse_text, *start));
    // A leaf over blanks of the source is a `;` a repair put in the parse text.
    leaves.retain(|&(s, e)| !text[s..e].trim().is_empty());
    leaves.extend(masked_words(text, parse_text));
    leaves.sort_unstable();
    hidden_spaces(text, &leaves, &mut comments);
    let b = B {
        src: &src,
        leaves,
        dialect,
        consumed: RefCell::new(HashSet::new()),
        strict_words: match dialect {
            Dialect::JavaScript => flow::strict_words(text),
            Dialect::TypeScript => HashSet::new(),
        },
    };
    let shaped = b.program(root);
    let comments: Vec<Comment> = comments.iter().map(|&(s, e)| b.comment(s, e)).collect();
    let placed = place_comments(&src, shaped, comments);
    drop(tree);
    Ok(finished(&placed, &src, counting, at_start))
}

/// The start of the comment at `start` in the original text: a repair moves the `/*` of a comment by
/// one to put a line break before it.
fn whole_comment(text: &str, parse_text: &str, start: usize) -> usize {
    let moved = |at: &usize| text.as_bytes()[*at] == b'/' && parse_text.as_bytes()[*at] == b'\n';
    start.checked_sub(1).filter(moved).unwrap_or(start)
}

/// The runs of the original text that the parse text overwrote with spaces: words a repair hid from
/// tree-sitter, which the builder still reads as tokens.
fn masked_words(text: &str, parse_text: &str) -> Vec<(usize, usize)> {
    let mut words = Vec::new();
    let mut start: Option<usize> = None;
    for (i, (a, b)) in text.bytes().zip(parse_text.bytes()).enumerate() {
        let hidden = a != b && b == b' ' && !a.is_ascii_whitespace();
        match (hidden, start) {
            (true, None) => start = Some(i),
            (false, Some(s)) => {
                words.push((s, i));
                start = None;
            }
            _ => {}
        }
    }
    if let Some(s) = start {
        words.push((s, text.len()));
    }
    words
}

fn is_comment(node: Node) -> bool {
    matches!(node.kind(), "comment" | "html_comment")
}

fn collect(node: Node, leaves: &mut Vec<(usize, usize)>, comments: &mut Vec<(usize, usize)>) {
    if is_comment(node) {
        comments.push((node.start_byte(), node.end_byte()));
        return;
    }
    if node.is_missing() {
        return;
    }
    if matches!(node.kind(), "string" | "regex" | "jsx_text" | "number") || node.child_count() == 0
    {
        if node.end_byte() > node.start_byte() {
            leaves.push((node.start_byte(), node.end_byte()));
        }
        return;
    }
    let mut cursor = node.walk();
    for child in node.children(&mut cursor) {
        collect(child, leaves, comments);
    }
}

/// The runs of `WhiteSpaces` the lexers put on the hidden channel that Java's `isBlank` does not
/// call blank (a no-break space), which the tree keeps as comments.
fn hidden_spaces(text: &str, leaves: &[(usize, usize)], comments: &mut Vec<(usize, usize)>) {
    let mut taken: Vec<(usize, usize)> = leaves.iter().chain(comments.iter()).copied().collect();
    taken.sort_unstable();
    let mut gaps = Vec::new();
    let mut pos = 0;
    for &(s, e) in &taken {
        if s > pos {
            gaps.push((pos, s));
        }
        pos = pos.max(e);
    }
    gaps.push((pos, text.len()));
    for (s, e) in gaps {
        let mut run: Option<usize> = None;
        let mut has_nbsp = false;
        for (i, c) in text[s..e]
            .char_indices()
            .chain(std::iter::once((e - s, '\n')))
        {
            let space = matches!(c, '\t' | '\u{b}' | '\u{c}' | ' ' | '\u{a0}');
            match (space, run) {
                (true, None) => {
                    run = Some(s + i);
                    has_nbsp = c == '\u{a0}';
                }
                (true, Some(_)) => has_nbsp |= c == '\u{a0}',
                (false, Some(start)) => {
                    if has_nbsp {
                        comments.push((start, s + i));
                    }
                    run = None;
                }
                (false, None) => {}
            }
        }
    }
    comments.sort_unstable();
}

/// The first `ERROR` or `MISSING` node under `node`.
fn first_error<'t>(node: Node<'t>, text: &str) -> Option<Node<'t>> {
    if !node.has_error() {
        return None;
    }
    if (node.is_error() || node.is_missing())
        && !empty_type_parameters(node)
        && !bare_ampersand(node)
        && !node.parent().is_some_and(|p| {
            accessor_gap(p, text).is_some_and(|(a, _)| a.next_sibling() == Some(node))
        })
    {
        return Some(node);
    }
    let mut cursor = node.walk();
    node.children(&mut cursor)
        .collect::<Vec<_>>()
        .into_iter()
        .find_map(|child| first_error(child, text))
}

/// A `&` in JSX text that starts no character reference: tree-sitter reports an error, while the
/// ANTLR lexer reads it as text.
/// The same `&` inside the string of a JSX attribute, which the ANTLR lexer keeps in the string.
fn bare_ampersand(node: Node) -> bool {
    node.is_error()
        && node.parent().is_some_and(|p| {
            p.kind() == "jsx_element"
                || p.kind() == "string" && p.parent().is_some_and(|a| a.kind() == "jsx_attribute")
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

fn result(unit: &SourceUnit, shaped: Result<SyntaxNode, (usize, usize)>) -> ParseResult {
    parse_result(unit.path(), "program", shaped)
}

impl LanguageFrontend for TypeScriptFrontend {
    fn count_nodes(&self, unit: &SourceUnit, max_nodes: u64) -> NodeCount {
        counted(Self::shape_within(unit.text(), unit.path().ends_with(".tsx"), max_nodes, true), max_nodes)
    }

    fn parse(&self, unit: &SourceUnit) -> ParseResult {
        let jsx = unit.path().ends_with(".tsx");
        result(unit, Self::shape_text(unit.text(), jsx))
    }
}

impl LanguageFrontend for JavaScriptFrontend {
    fn count_nodes(&self, unit: &SourceUnit, max_nodes: u64) -> NodeCount {
        counted(Self::shape_within(unit.text(), max_nodes, true), max_nodes)
    }

    fn parse(&self, unit: &SourceUnit) -> ParseResult {
        result(unit, Self::shape_text(unit.text()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ward_analysis_api::domain::ir::AnalysisLanguage;

    const LIMIT: u64 = 100;

    fn dense() -> String {
        "const x = [1, 2]; /* c */ // d\n".repeat(300)
    }

    fn unit(path: &str, language: AnalysisLanguage, text: &str) -> SourceUnit {
        SourceUnit::new(path, language, text).expect("unit")
    }

    #[test]
    fn the_typescript_builder_stops_making_nodes_at_the_limit_of_a_dense_file() {
        let text = dense();
        let all = TypeScriptFrontend::shape_text(&text, false).expect("shapes").node_count();
        let (tree, built) = TypeScriptFrontend::shape_within(&text, false, LIMIT, false).expect("shapes");
        assert!(all > 10 * LIMIT, "the file is dense: {all} nodes");
        assert!(tree.is_none());
        assert!(built > LIMIT && built <= LIMIT + 20, "the count stopped at {built}");
    }

    #[test]
    fn the_javascript_builder_stops_making_nodes_at_the_limit_of_a_dense_file() {
        let text = dense();
        let all = JavaScriptFrontend::shape_text(&text).expect("shapes").node_count();
        let (tree, built) = JavaScriptFrontend::shape_within(&text, LIMIT, false).expect("shapes");
        assert!(all > 10 * LIMIT, "the file is dense: {all} nodes");
        assert!(tree.is_none());
        assert!(built > LIMIT && built <= LIMIT + 20, "the count stopped at {built}");
    }

    #[test]
    fn a_file_within_the_limit_is_counted_exactly_and_one_over_it_is_over() {
        let text = dense();
        let ts = TypeScriptFrontend::shape_text(&text, false).expect("shapes").node_count();
        let typescript = unit("dense.ts", AnalysisLanguage::TypeScript, &text);
        assert_eq!(TypeScriptFrontend.count_nodes(&typescript, ts), NodeCount::Within(ts));
        assert_eq!(TypeScriptFrontend.count_nodes(&typescript, ts - 1), NodeCount::Over);
        let js = JavaScriptFrontend::shape_text(&text).expect("shapes").node_count();
        let javascript = unit("dense.js", AnalysisLanguage::JavaScript, &text);
        assert_eq!(JavaScriptFrontend.count_nodes(&javascript, js), NodeCount::Within(js));
        assert_eq!(JavaScriptFrontend.count_nodes(&javascript, js - 1), NodeCount::Over);
    }
}
