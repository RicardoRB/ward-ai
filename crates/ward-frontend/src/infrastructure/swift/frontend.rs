//! The Swift `LanguageFrontend`: lex, parse with the rules of `SwiftParser.g4`, and map the parse to
//! the tree rules see, comments placed as `SyntaxTreeMapper` places them. A file with a lexer or
//! syntax error gets one syntax finding and an empty tree, so no rule runs on it.

use super::lexer::{Channel, Token, lex};
use super::lookahead::Stream;
use super::parser::{Failure, Node, Parser, RuleNode};
use super::grammar::Grammar;
use ward_frontend_core::infrastructure::measure::{Measured, SWIFT, measure};
use ward_frontend_core::infrastructure::source::{Shaped, Tok, span_between, token_span};
use ward_analysis_api::domain::ir::{
    AnalysisFinding, AnalysisSeverity, FindingDetail, KindNames, SourceUnit, Span, SyntaxNode,
};
use ward_analysis_api::domain::port::{LanguageFrontend, NodeCount, ParseResult};

/// The rule id of every syntax finding.
const SYNTAX_RULE_ID: &str = "syntax";

/// The stack of the parser thread: deep nesting recurses, and `MAX_DEPTH` stops it well before.
const PARSER_STACK: usize = 512 * 1024 * 1024;

/// Parses Swift into the `SwiftParser.g4` tree.
#[derive(Debug, Clone, Copy, Default)]
pub struct SwiftFrontend;

/// Why a file has no tree: where, and what to say.
type Rejected = (usize, usize, &'static str);

impl SwiftFrontend {
    /// The tree of `text`, or the place of the first syntax error.
    ///
    /// # Errors
    /// Returns the 1-based line and column of the first lexer or syntax error, and its message.
    pub fn tree(text: &str) -> Result<SyntaxNode, Rejected> {
        let shaped = Self::tree_within(text, u64::MAX)?;
        Ok(shaped.0.unwrap_or_else(|| SyntaxNode::leaf("top_level", Span::NOWHERE)))
    }

    /// The tree of `text` read as a fragment, or none when it is no Swift program: a syntax error,
    /// or a text that the parser panics on, which it does every time.
    #[must_use]
    pub fn fragment(text: &str) -> Option<SyntaxNode> {
        let shaped = on_parser_thread(|| parse_text(text, u64::MAX)).ok()?.ok()?;
        Some(shaped.0.unwrap_or_else(|| SyntaxNode::leaf("top_level", Span::NOWHERE)))
    }

    /// The tree of `text`, or none when it has more than `max_nodes` nodes: a file with more
    /// tokens than that is not parsed, and a parse with more rule nodes and tokens is not mapped.
    fn tree_within(text: &str, max_nodes: u64) -> Result<Shaped, Rejected> {
        raised(|| parse_text(text, max_nodes))
    }
}

/// What `parse` gives on the parser thread. Its panic is raised again on this thread, as that of
/// any frontend: a syntax error would say that the text is wrong and be remembered for it.
fn raised<T: Send>(parse: impl FnOnce() -> T + Send) -> T {
    on_parser_thread(parse).unwrap_or_else(|panic| std::panic::resume_unwind(panic))
}

/// Runs `parse` on a thread with the parser's stack; the error is its panic. A thread that cannot
/// start is a panic of the caller: no other stack is known to hold the deepest nesting the parser
/// accepts, and an overflow aborts the process.
fn on_parser_thread<T: Send>(parse: impl FnOnce() -> T + Send) -> std::thread::Result<T> {
    std::thread::scope(|scope| {
        std::thread::Builder::new()
            .name("swift-parser".into())
            .stack_size(PARSER_STACK)
            .spawn_scoped(scope, parse)
            .map_or_else(|error| std::panic::panic_any(format!("the Swift parser thread did not start: {}", error.kind())), std::thread::ScopedJoinHandle::join)
    })
}

/// What the formatter's safety checks read: the line of the first lexer or syntax error, every
/// token but whitespace and `EOF`, and each rule of the parse by its grammar name and start line.
pub(crate) struct FormatView {
    pub(crate) error_line: Option<usize>,
    /// Kind (`comment` for a hidden token), text and line of each token.
    pub(crate) tokens: Vec<(String, String, usize)>,
    pub(crate) rules: Vec<(String, usize)>,
}

/// The view of `text` the formatter checks, parsed on the parser thread.
pub(crate) fn format_view(text: &str) -> FormatView {
    std::thread::scope(|scope| {
        std::thread::Builder::new()
            .name("swift-format-parser".into())
            .stack_size(PARSER_STACK)
            .spawn_scoped(scope, || view(text))
            .ok()
            .and_then(|thread| thread.join().ok())
            .unwrap_or(FormatView { error_line: Some(1), tokens: Vec::new(), rules: Vec::new() })
    })
}

fn view(text: &str) -> FormatView {
    let (all, errors) = lex(text);
    let tokens = all
        .iter()
        .filter(|token| token.kind != "WS")
        .map(|token| {
            let kind =
                if token.channel == Channel::Default { token.kind.clone() } else { "comment".into() };
            (kind, token.text.clone(), token.line)
        })
        .collect();
    let lexed = errors.iter().map(|error| error.line).min();
    let stream = Stream::new(all, text);
    let (parsed, rules) = match Parser::new(&stream).and_then(|parser| {
        let grammar = parser.grammar();
        parser.parse().map(|root| (grammar, root))
    }) {
        Ok((grammar, root)) => {
            let mut rules = Vec::new();
            rule_lines(grammar, &root, &stream, &mut rules);
            (None, rules)
        }
        Err(Failure::Syntax(p) | Failure::TooDeep(p)) => (Some(stream.lt(p, 1).line), Vec::new()),
        Err(Failure::Grammar) => (Some(1), Vec::new()),
    };
    let error_line = match (lexed, parsed) {
        (Some(a), Some(b)) => Some(a.min(b)),
        (a, b) => a.or(b),
    };
    FormatView { error_line, tokens, rules }
}

fn rule_lines(grammar: &Grammar, node: &RuleNode, stream: &Stream, out: &mut Vec<(String, usize)>) {
    out.push((grammar.rules[node.rule].name.clone(), stream.lt(node.start, 1).line));
    for child in &node.children {
        if let Node::Rule(rule) = child {
            rule_lines(grammar, rule, stream, out);
        }
    }
}

fn parse_text(text: &str, max_nodes: u64) -> Result<Shaped, Rejected> {
    let (tokens, errors) = lex(text);
    if let Some(error) = errors.first() {
        return Err((error.line, error.column, "syntax error"));
    }
    let stream = Stream::new(tokens, text);
    // Every token of the file is a node of its tree, so a file with more is over before it parses.
    if stream.on.len() as u64 > max_nodes {
        return Ok((None, stream.on.len() as u64));
    }
    let parser = Parser::new(&stream).map_err(|_| (1, 1, "the Swift grammar cannot be read"))?;
    let grammar = parser.grammar();
    match parser.parse() {
        Ok(root) if over(&root, max_nodes) => Ok((None, max_nodes.saturating_add(1))),
        Ok(root) => {
            let tree = Mapper { grammar, stream: &stream, next: 0, kinds: KindNames::default() }.rule(&root);
            let nodes = tree.node_count();
            Ok((Some(tree), nodes))
        }
        Err(Failure::Syntax(p)) => Err(place(&stream, p, "syntax error")),
        Err(Failure::TooDeep(p)) => Err(place(&stream, p, "syntax nests too deeply to parse")),
        Err(Failure::Grammar) => Err((1, 1, "the Swift grammar cannot be read")),
    }
}

/// Whether the parse has more than `max_nodes` rule nodes and tokens, counted without building the
/// tree the rules see.
fn over(root: &RuleNode, max_nodes: u64) -> bool {
    if max_nodes == u64::MAX {
        return false;
    }
    let (mut count, mut pending) = (0_u64, vec![root]);
    while let Some(rule) = pending.pop() {
        count += 1;
        for child in &rule.children {
            match child {
                Node::Tok(_) => count += 1,
                Node::Rule(inner) => pending.push(inner),
            }
        }
        if count > max_nodes {
            return true;
        }
    }
    false
}

fn place(stream: &Stream, p: usize, message: &'static str) -> Rejected {
    let token = stream.lt(p, 1);
    (token.line, token.column + 1, message)
}

fn tok(token: &Token) -> Tok {
    let start = i64::try_from(token.start).unwrap_or(0);
    let eof = token.kind == "EOF";
    Tok {
        kind: token.kind.clone().into(),
        line: token.line,
        col: token.column,
        start,
        stop: if eof { start - 1 } else { i64::try_from(token.stop).unwrap_or(0) },
        eof,
    }
}

struct Mapper<'s> {
    grammar: &'s Grammar,
    stream: &'s Stream,
    /// The next token of the whole stream whose comment is not placed yet.
    next: usize,
    /// The kinds of this tree, each name made once for all its nodes.
    kinds: KindNames,
}

impl Mapper<'_> {
    fn rule(&mut self, node: &RuleNode) -> SyntaxNode {
        let mut children = Vec::new();
        for child in &node.children {
            let first = match child {
                Node::Tok(p) => self.stream.index(*p),
                Node::Rule(rule) => self.stream.index(rule.start),
            };
            self.comments_before(first, &mut children);
            children.push(match child {
                Node::Tok(p) => self.token(*p),
                Node::Rule(rule) => self.rule(rule),
            });
        }
        SyntaxNode {
            kind: self.kinds.kind(&self.grammar.rules[node.rule].kind),
            span: self.span(node),
            fields: ward_analysis_api::domain::ir::Fields::default(),
            children: children.into(),
        }
    }

    fn span(&self, node: &RuleNode) -> Span {
        let start = tok(self.stream.lt(node.start, 1));
        let stop = match node.end.checked_sub(1) {
            Some(last) if node.end > node.start => tok(self.stream.lt(last, 1)),
            _ => Tok { stop: start.start - 1, ..start.clone() },
        };
        span_between(&start, &stop)
    }

    fn token(&mut self, p: usize) -> SyntaxNode {
        let token = self.stream.lt(p, 1);
        let mut node = SyntaxNode::leaf(self.kinds.kind(&token.kind), token_span(&tok(token)));
        node.fields.insert("text", token.text.clone());
        node
    }

    fn comments_before(&mut self, first: usize, out: &mut Vec<SyntaxNode>) {
        while self.next < first {
            let token = &self.stream.all[self.next];
            if token.channel != Channel::Default && !token.text.trim().is_empty() {
                out.push(comment(token));
            }
            self.next += 1;
        }
    }
}

/// A comment leaf, with the span `SyntaxSpans.comment` gives: its end column counts UTF-16 units.
fn comment(token: &Token) -> SyntaxNode {
    let text = &token.text;
    let units: Vec<u16> = text.encode_utf16().collect();
    let newlines = text.matches('\n').count();
    let end_column = if newlines == 0 {
        token.column + units.len()
    } else {
        let last = units.iter().rposition(|&u| u == u16::from(b'\n')).unwrap_or(0);
        (units.len() - last - 1).max(1)
    };
    let span = Span::new(
        token.line,
        token.column + 1,
        token.line + newlines,
        end_column.max(1),
        token.start,
        token.stop + 1,
    )
    .unwrap_or(Span::NOWHERE);
    let mut node = SyntaxNode::leaf("comment", span);
    node.fields.insert("text", text.clone());
    node
}

impl SwiftFrontend {
    /// The node count of `text`, read piece by piece.
    pub(crate) fn measured(text: &str, max_nodes: u64) -> Measured {
        measure(text, max_nodes, &SWIFT, |piece, max| {
            Self::tree_within(piece, max).map_err(|(line, column, _)| (line, column))
        })
    }
}

impl LanguageFrontend for SwiftFrontend {
    fn count_nodes(&self, unit: &SourceUnit, max_nodes: u64) -> NodeCount {
        Self::measured(unit.text(), max_nodes).count
    }

    fn parse(&self, unit: &SourceUnit) -> ParseResult {
        match Self::tree(unit.text()) {
            Ok(tree) => ParseResult { tree, diagnostics: Vec::new() },
            Err((line, column, message)) => {
                let detail = FindingDetail {
                    rule_id: SYNTAX_RULE_ID.to_string(),
                    severity: AnalysisSeverity::Error,
                    message: message.to_string(),
                };
                ParseResult {
                    tree: SyntaxNode::leaf("top_level", Span::NOWHERE),
                    diagnostics: AnalysisFinding::new(
                        detail,
                        Some(unit.path().to_string()),
                        Some((line, column)),
                    )
                    .ok()
                    .into_iter()
                    .collect(),
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ward_analysis_api::domain::ir::AnalysisLanguage;

    #[test]
    fn a_panic_of_the_parser_is_raised_and_not_a_syntax_error() {
        let outcome = std::panic::catch_unwind(|| raised(|| -> Result<Shaped, Rejected> { std::panic::panic_any("the parser broke") }));
        assert_eq!(outcome.err().and_then(|panic| panic.downcast_ref::<&str>().copied()), Some("the parser broke"));
    }

    fn dense() -> String {
        "let x = [1, 2]\n".repeat(300)
    }

    fn unit(text: &str) -> SourceUnit {
        SourceUnit::new("Dense.swift", AnalysisLanguage::Swift, text).expect("unit")
    }

    #[test]
    fn a_file_with_more_tokens_than_the_limit_is_not_parsed() {
        let (tree, tokens) = SwiftFrontend::tree_within(&dense(), 100).expect("shapes");
        assert!(tree.is_none());
        assert!(tokens > 100, "the token count {tokens} is the evidence");
    }

    #[test]
    fn a_parse_with_more_nodes_than_the_limit_is_not_mapped() {
        let text = dense();
        let all = SwiftFrontend::tree(&text).expect("shapes").node_count();
        let limit = 2_500;
        assert!(all > limit, "the file has {all} nodes, more than it has tokens");
        let (tree, built) = SwiftFrontend::tree_within(&text, limit).expect("shapes");
        assert!(tree.is_none());
        assert_eq!(built, limit + 1, "the parse was read, not mapped");
    }

    #[test]
    fn a_file_within_the_limit_is_counted_exactly_and_one_over_it_is_over() {
        let text = dense();
        let all = SwiftFrontend::tree(&text).expect("shapes").node_count();
        assert_eq!(SwiftFrontend.count_nodes(&unit(&text), all), NodeCount::Within(all));
        assert_eq!(SwiftFrontend.count_nodes(&unit(&text), all - 1), NodeCount::Over);
    }
}
