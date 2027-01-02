//! Macro calls, token trees and `macro_rules!`, read from the token stream; the arguments of the
//! std macros whose arguments are expressions are parsed again, as `RustMacroArguments` does.

use super::builder::{B, named};
use super::readable::arguments;
use ward_frontend_core::infrastructure::rule_node::{J, UNPLACED, r};
use tree_sitter::{Node, Parser, Point, Range, Tree};

/// The tokens of `macro_rules! name` before the opening delimiter of the definition.
const MACRO_RULES_HEAD: usize = 3;
/// The tokens of a macro matcher `$name:fragment`.
const MACRO_MATCH_TOKENS: usize = 4;

/// The macros of std whose arguments are expressions.
const NAMES: &[&str] = &[
    "assert",
    "assert_eq",
    "assert_ne",
    "debug_assert",
    "debug_assert_eq",
    "debug_assert_ne",
    "dbg",
    "eprint",
    "eprintln",
    "format",
    "format_args",
    "panic",
    "print",
    "println",
    "todo",
    "unimplemented",
    "unreachable",
    "vec",
    "write",
    "writeln",
];

const KEYWORDS: &[&str] = &[
    "'as'", "'break'", "'const'", "'continue'", "'crate'", "'else'", "'enum'", "'extern'",
    "'false'", "'fn'", "'for'", "'if'", "'impl'", "'in'", "'let'", "'loop'", "'match'", "'mod'",
    "'move'", "'mut'", "'pub'", "'ref'", "'return'", "'self'", "'Self'", "'static'", "'struct'",
    "'super'", "'trait'", "'true'", "'type'", "'unsafe'", "'use'", "'where'", "'while'",
    "'async'", "'await'", "'dyn'", "'abstract'", "'become'", "'box'", "'do'", "'final'",
    "'macro'", "'override'", "'priv'", "'typeof'", "'unsized'", "'virtual'", "'yield'", "'try'",
    "'union'", "''static'",
];

const OPEN: &[&str] = &["'('", "'['", "'{'"];
const CLOSE: &[&str] = &["')'", "']'", "'}'"];
/// The text the arguments are wrapped in to parse them as the elements of an array.
const WRAP: &str = "fn f(){";

// Macro invocations and token trees.
impl B<'_, '_> {
    /// `macroInvocation`.
    pub(super) fn macro_invocation(&self, n: Node) -> J {
        let mut out = self.macro_head(n);
        if let Some(tt) = self.token_tree_of(n) {
            out.push(match self.arguments_of(n, tt) {
                Some(args) => r(self.src, "delimTokenTree", args),
                None => self.delim_token_tree(tt),
            });
        }
        r(self.src, "macroInvocation", out)
    }

    /// `macroInvocationSemi`: the delimiters and token trees are its own children.
    pub(super) fn macro_semi(&self, n: Node, end: usize) -> J {
        let mut out = self.macro_head(n);
        if let Some(tt) = self.token_tree_of(n) {
            match self.arguments_of(n, tt) {
                // 0.12.x leaves the comments among the arguments of a statement macro for the closing delimiter.
                Some(mut args) if args.len() > 2 => {
                    let close = args.pop();
                    let open = args.remove(0);
                    out.push(open);
                    out.push(r(self.src, UNPLACED, args));
                    out.extend(close);
                }
                Some(args) => out.extend(args),
                None => out.extend(self.delimited(tt.start_byte(), tt.end_byte())),
            }
        }
        if end > n.end_byte() {
            out.extend(self.toks(n.end_byte(), end));
        }
        r(self.src, "macroInvocationSemi", out)
    }

    fn token_tree_of<'t>(&self, n: Node<'t>) -> Option<Node<'t>> {
        named(n).into_iter().find(|c| c.kind() == "token_tree")
    }

    /// The path and `!` of a macro call.
    fn macro_head(&self, n: Node) -> Vec<J> {
        let bang = self.token_tree_of(n).map_or(n.end_byte(), |tt| tt.start_byte());
        let i = self.idx(bang) - 1;
        let path_start = n.start_byte();
        vec![self.simple_path(path_start, self.toks[i].start), self.tok(i)]
    }

    /// `delimTokenTree` of a `token_tree` node.
    pub(super) fn delim_token_tree(&self, tt: Node) -> J {
        r(self.src, "delimTokenTree", self.delimited(tt.start_byte(), tt.end_byte()))
    }

    /// The opening delimiter, the token trees and the closing delimiter of bytes `s..e`.
    fn delimited(&self, s: usize, e: usize) -> Vec<J> {
        let (open, close) = (self.idx(s), self.idx(e) - 1);
        let mut out = vec![self.tok(open)];
        out.extend(self.token_trees(open + 1, close));
        out.push(self.tok(close));
        out
    }

    /// The matching closing delimiter of the opening delimiter at `open`.
    pub(super) fn matching(&self, open: usize) -> usize {
        let mut depth = 0;
        let mut i = open;
        while i < self.toks.len() {
            if OPEN.contains(&self.kind(i)) {
                depth += 1;
            } else if CLOSE.contains(&self.kind(i)) {
                depth -= 1;
                if depth == 0 {
                    return i;
                }
            }
            i += 1;
        }
        self.toks.len() - 1
    }

    /// `tokenTree` nodes of tokens `i..end`.
    pub(super) fn token_trees(&self, mut i: usize, end: usize) -> Vec<J> {
        let mut out = Vec::new();
        let mut run = Vec::new();
        while i < end {
            if OPEN.contains(&self.kind(i)) {
                if !run.is_empty() {
                    out.push(r(self.src, "tokenTree", std::mem::take(&mut run)));
                }
                let close = self.matching(i);
                let mut delim = vec![self.tok(i)];
                delim.extend(self.token_trees(i + 1, close));
                delim.push(self.tok(close));
                out.push(r(self.src, "tokenTree", vec![r(self.src, "delimTokenTree", delim)]));
                i = close + 1;
            } else {
                run.push(r(self.src, "tokenTreeToken", vec![self.tree_token(i, false)]));
                i += 1;
            }
        }
        if !run.is_empty() {
            out.push(r(self.src, "tokenTree", run));
        }
        out
    }

    /// The rule of one token of a token tree (`macroMatchToken` when `matcher`).
    pub(super) fn tree_token(&self, i: usize, matcher: bool) -> J {
        let k = self.kind(i);
        let tok = self.tok(i);
        match k {
            "'$'" if !matcher => tok,
            "'*'" | "'+'" | "'?'" => r(self.src, "macroRepOp", vec![tok]),
            _ if KEYWORDS.contains(&k) => {
                r(self.src, "macroIdentifierLikeToken", vec![r(self.src, "keyword", vec![tok])])
            }
            _ if self.is_ident(i) => {
                r(self.src, "macroIdentifierLikeToken", vec![r(self.src, "identifier", vec![tok])])
            }
            "''_'" | "'$crate'" | "LIFETIME_OR_LABEL" => r(self.src, "macroIdentifierLikeToken", vec![tok]),
            _ if k.ends_with("LITERAL") => {
                r(self.src, "macroLiteralToken", vec![r(self.src, "literalExpression", vec![tok])])
            }
            _ => r(self.src, "macroPunctuationToken", vec![tok]),
        }
    }
}

// Macro arguments.
impl B<'_, '_> {
    /// The delimiters and the expressions of the arguments of a std macro, or `None`.
    fn arguments_of(&self, n: Node, tt: Node) -> Option<Vec<J>> {
        let bang = self.idx(tt.start_byte()) - 1;
        let name = self.toks.get(bang.checked_sub(1)?)?;
        if !NAMES.contains(&&self.src.text[name.start..name.end]) {
            return None;
        }
        let (open, close) = (tt.start_byte(), tt.end_byte() - 1);
        if self.idx(open + 1) >= self.idx(close) || open < WRAP.len() {
            return None;
        }
        let _ = n;
        let text = arguments(format!("[{}];}}", &self.src.text[open + 1..close]));
        let tree = self.parse_in_place(&text, open)?;
        if tree.root_node().has_error() {
            return None;
        }
        let array = tree
            .root_node()
            .descendant_for_byte_range(open, open + 1)?;
        let array = std::iter::successors(Some(array), Node::parent)
            .find(|a| a.kind() == "array_expression" && a.start_byte() == open)?;
        let mut out = vec![self.tok_at(open)];
        out.extend(self.macro_arguments(array));
        out.push(self.tok_at(close));
        Some(out)
    }

    /// The tree of `fn f(){` followed by `text`, which stands at byte `at` of the file. Only these
    /// two parts are read, so a call costs as much as its arguments, and the nodes have the
    /// offsets of the file. They are on the first line, as if only blanks stood before them.
    fn parse_in_place(&self, text: &str, at: usize) -> Option<Tree> {
        let ranges = [placed(WRAP, 0), placed(text, at)];
        #[cfg(test)]
        self.handed_to_parser.set(self.handed_to_parser.get() + ranges.iter().map(|range| range.end_byte - range.start_byte).sum::<usize>());
        let mut parser = Parser::new();
        parser.set_language(&tree_sitter_rust::LANGUAGE.into()).ok()?;
        parser.set_included_ranges(&ranges).ok()?;
        // the lexer goes from one range to the next and reads nothing between them
        let mut read = |offset: usize, _: Point| -> &[u8] {
            let (part, start) = if offset < WRAP.len() { (WRAP, 0) } else { (text, at) };
            offset.checked_sub(start).and_then(|from| part.as_bytes().get(from..)).unwrap_or_default()
        };
        parser.parse_with_options(&mut read, None, None)
    }

    /// The children of `macroArguments`: expressions, named arguments, `,` and `;`.
    fn macro_arguments(&self, array: Node) -> Vec<J> {
        let mut out = Vec::new();
        let mut attrs = Vec::new();
        let mut cursor = array.walk();
        for c in array.children(&mut cursor) {
            match c.kind() {
                "[" | "]" | "line_comment" | "block_comment" => {}
                "attribute_item" => attrs.push(self.outer_attr(c)),
                "," | ";" => out.push(self.tok_at(c.start_byte())),
                "assignment_expression" if self.named_argument(c) => {
                    let mut arg = Vec::new();
                    if let (Some(l), Some(v)) = (c.child_by_field_name("left"), c.child_by_field_name("right")) {
                        arg.push(self.ident_at(l.start_byte()));
                        arg.extend(self.toks(l.end_byte(), v.start_byte()));
                        arg.push(self.expr(v));
                    }
                    out.push(r(self.src, "macroNamedArgument", arg));
                }
                _ => out.push(self.attributed(std::mem::take(&mut attrs), c)),
            }
        }
        out
    }

    fn named_argument(&self, c: Node) -> bool {
        c.child_by_field_name("left").is_some_and(|l| l.kind() == "identifier")
    }
}

/// The range that `text` takes at byte and column `at` of the first line.
fn placed(text: &str, at: usize) -> Range {
    let lines = text.bytes().filter(|byte| *byte == b'\n').count();
    let column = text.rfind('\n').map_or(at + text.len(), |newline| text.len() - newline - 1);
    Range {
        start_byte: at,
        end_byte: at + text.len(),
        start_point: Point { row: 0, column: at },
        end_point: Point { row: lines, column },
    }
}

// macro_rules definitions.
impl B<'_, '_> {
    /// `macroRulesDefinition`.
    pub(super) fn macro_rules(&self, n: Node) -> J {
        let start = self.idx(n.start_byte());
        let mut out = vec![self.tok(start), self.tok(start + 1), self.ident(start + 2)];
        let open = start + MACRO_RULES_HEAD;
        let close = self.matching(open);
        let mut def = vec![self.tok(open)];
        def.push(self.macro_rule_list(open + 1, close));
        def.push(self.tok(close));
        if self.kind(close + 1) == "';'" && self.toks[close + 1].start < n.end_byte() {
            def.push(self.tok(close + 1));
        }
        out.push(r(self.src, "macroRulesDef", def));
        r(self.src, "macroRulesDefinition", out)
    }

    fn macro_rule_list(&self, mut i: usize, end: usize) -> J {
        let mut out = Vec::new();
        while i < end {
            if self.kind(i) == "';'" {
                out.push(self.tok(i));
                i += 1;
                continue;
            }
            let matcher_end = self.matching(i);
            let matcher = self.macro_matcher(i, matcher_end);
            let arrow = matcher_end + 1;
            let body = arrow + 1;
            let body_end = self.matching(body);
            let mut transcriber = vec![self.tok(body)];
            transcriber.extend(self.token_trees(body + 1, body_end));
            transcriber.push(self.tok(body_end));
            out.push(r(self.src,
                "macroRule",
                vec![
                    matcher,
                    self.tok(arrow),
                    r(self.src, "macroTranscriber", vec![r(self.src, "delimTokenTree", transcriber)]),
                ],
            ));
            i = body_end + 1;
        }
        r(self.src, "macroRules", out)
    }

    fn macro_matcher(&self, open: usize, close: usize) -> J {
        let mut out = vec![self.tok(open)];
        out.extend(self.macro_matches(open + 1, close));
        out.push(self.tok(close));
        r(self.src, "macroMatcher", out)
    }

    fn macro_matches(&self, mut i: usize, end: usize) -> Vec<J> {
        let mut out = Vec::new();
        let mut run = Vec::new();
        while i < end {
            let k = self.kind(i);
            if OPEN.contains(&k) || k == "'$'" {
                if !run.is_empty() {
                    out.push(r(self.src, "macroMatch", std::mem::take(&mut run)));
                }
                let (node, next) = if k == "'$'" {
                    self.dollar_match(i, end)
                } else {
                    let close = self.matching(i);
                    (r(self.src, "macroMatch", vec![self.macro_matcher(i, close)]), close + 1)
                };
                out.push(node);
                i = next;
            } else {
                run.push(r(self.src, "macroMatchToken", vec![self.tree_token(i, true)]));
                i += 1;
            }
        }
        if !run.is_empty() {
            out.push(r(self.src, "macroMatch", run));
        }
        out
    }

    /// `$name:frag` or `$( .. ) sep? op`.
    fn dollar_match(&self, i: usize, end: usize) -> (J, usize) {
        if self.kind(i + 1) == "'('" {
            let close = self.matching(i + 1);
            let mut out = vec![self.tok(i), self.tok(i + 1)];
            out.extend(self.macro_matches(i + 2, close));
            out.push(self.tok(close));
            let mut next = close + 1;
            if next < end && !matches!(self.kind(next), "'*'" | "'+'" | "'?'") {
                out.push(r(self.src, "macroRepSep", vec![self.rep_sep(next)]));
                next += 1;
            }
            if next < end {
                out.push(r(self.src, "macroRepOp", vec![self.tok(next)]));
                next += 1;
            }
            return (r(self.src, "macroMatch", out), next);
        }
        let name = if self.is_ident(i + 1) {
            r(self.src, "identifier", vec![self.tok(i + 1)])
        } else {
            r(self.src, "keyword", vec![self.tok(i + 1)])
        };
        let out = vec![
            self.tok(i),
            name,
            self.tok(i + 2),
            r(self.src, "macroFragSpec", vec![self.ident(i + 3)]),
        ];
        (r(self.src, "macroMatch", out), i + MACRO_MATCH_TOKENS)
    }

    fn rep_sep(&self, i: usize) -> J {
        match self.tree_token(i, true) {
            J::R("macroRepOp", mut kids) => kids.remove(0),
            other => other,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::frontend::RustFrontend;

    #[test]
    fn what_the_macro_parser_reads_grows_with_the_arguments_and_not_with_the_file() {
        let source = |calls: usize| format!("fn f() {{\n{}}}\n", "    println!(\"{}\", value);\n".repeat(calls));
        let few = RustFrontend::handed_to_the_macro_parser(&source(200));
        let many = RustFrontend::handed_to_the_macro_parser(&source(400));
        assert!(few > 0 && few < source(200).len(), "{few}");
        assert_eq!(many, 2 * few);
    }
}
