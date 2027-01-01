//! `shape`: a pattern over the syntax tree that `forbidden-node` checks a node against (#1032).
//!
//! A shape matches node kinds, operators, names and literal values, never the joined text of a
//! node, so the same characters inside a string literal or a comment (a token of another kind, or
//! no node at all) do not match.
//!
//! ```text
//! shape   = node | atom
//! node    = "(" kinds item* ")"      the node has these direct children, in order
//!         | "(|" shape+ ")"          one of the shapes
//!         | "(^" shape ")"           the node or a node below it has the shape
//!         | "(!" shape ")"           the node does not have the shape
//!         | "(&" shape+ ")"          the node has every one of the shapes
//! item    = ".." | "(+" shape ")" | (node | atom) ["*"]   ".." stands for any number of children;
//!                                    "(+ p)" is one or more children, a trailing "*" zero or more
//! atom    = ["$" ["~" | "\""] name [":"]] ( "_" | "@chain" | ["!"] "#" names | kinds ["/" regex "/"] )
//! kinds   = kind ("|" kind)*         a node kind; a token kind is quoted, as in '=='
//! ```
//!
//! A pattern also matches through single-child wrappers: `expression` over `literalExpression` over
//! the token `'true'` is matched by `(expression 'true')`, so a shape names only the kinds it needs.
//! `#a|b` is an identifier token spelled `a` or `b`, `@chain` is a name or a field chain
//! (`a`, `self.b.0`), and `kind/regex/` applies the regex to a single token of that kind, never to
//! the text of a larger node. The node a check visits is matched as it is, without looking through
//! wrappers, so a wrapper and the node inside it are not both reported. `$x` binds what the atom matches, and a later `$x` must match the same
//! tokens. `$~x` binds a folded spelling: the text without quotes, a leading `@`, `_` or `-`, in lower
//! case, so a later `$~x` meets a name and a string that spell the same words in another case.
use super::walk::{COMMENT_KIND, leaf_text, leaves, spaced_text};
use crate::domain::regex::{JavaRegex, Patterns};
use std::collections::BTreeSet;
use ward_analysis_api::domain::ir::SyntaxNode;

/// The token kinds a `@chain` may hold besides `'.'`.
const CHAIN_KINDS: [&str; 9] = [
    "NAME",
    "NON_KEYWORD_IDENTIFIER",
    "RAW_IDENTIFIER",
    "IDENTIFIER",
    "INTEGER_LITERAL",
    "'self'",
    "Identifier",
    "'init'",
    "'this'",
];

/// A parsed shape.
#[derive(Debug, Clone)]
pub struct Shape(Pattern);

#[derive(Debug, Clone)]
enum Pattern {
    Node { kinds: Vec<String>, items: Vec<Item> },
    Leaf { capture: Option<Capture>, test: Test },
    Alternatives(Vec<Pattern>),
    Within(Box<Pattern>),
    Not(Box<Pattern>),
    All(Vec<Pattern>),
}

impl Pattern {
    /// Each capture as written, and whether it stands under a `!` or a repeat.
    fn captures<'a>(&'a self, tied: bool, found: &mut Vec<(&'a str, bool)>) {
        match self {
            Self::Node { items, .. } => items.iter().for_each(|item| match item {
                Item::Gap => {}
                Item::Pattern(pattern) => pattern.captures(tied, found),
                Item::Repeat(pattern) | Item::Repeated(pattern) => pattern.captures(true, found),
            }),
            Self::Leaf { capture, .. } => found.extend(capture.iter().map(|capture| (capture.name.as_str(), tied))),
            Self::Alternatives(patterns) | Self::All(patterns) => patterns.iter().for_each(|pattern| pattern.captures(tied, found)),
            Self::Within(pattern) => pattern.captures(tied, found),
            Self::Not(pattern) => pattern.captures(true, found),
        }
    }
}

/// A `$name` or `$"name` capture; the second form binds the value of a string literal without its
/// quotes, or of a template reference without its `$`, so `$"a` repeated meets `a`, `"a"` and `$a`.
#[derive(Debug, Clone)]
struct Capture {
    name: String,
    unquote: bool,
    /// The `$~name` form: the value is folded (see [`fold`]) before it is bound or compared.
    folded: bool,
}

#[derive(Debug, Clone)]
enum Item {
    Gap,
    Pattern(Pattern),
    /// `(+ pattern)`: one or more consecutive children that each have the pattern.
    Repeat(Pattern),
    /// The pattern, repeated zero or more times (`item*`).
    Repeated(Pattern),
}

#[derive(Debug, Clone)]
enum Test {
    Any,
    Kinds(Vec<String>, Option<Box<JavaRegex>>),
    Names(BTreeSet<String>),
    /// An identifier that is not spelled as one of these names (`!#a|b`).
    NotNames(BTreeSet<String>),
    Chain,
}

impl Shape {
    /// Parses `text`.
    ///
    /// # Errors
    /// Fails with the reason when `text` is not a shape.
    pub fn parse(text: &str) -> Result<Self, String> {
        Self::parse_with(text, None)
    }

    /// Like `parse`, with the regexes of the shape shared through `patterns`.
    ///
    /// # Errors
    /// Fails with the reason when `text` is not a shape.
    pub fn parse_sharing(text: &str, patterns: &Patterns) -> Result<Self, String> {
        Self::parse_with(text, Some(patterns))
    }

    fn parse_with(text: &str, patterns: Option<&Patterns>) -> Result<Self, String> {
        let mut parser = Parser {
            chars: text.chars().collect(),
            at: 0,
            patterns,
        };
        let pattern = parser.pattern()?;
        parser.skip_space();
        if parser.at < parser.chars.len() {
            return Err(format!("shape '{text}' has text after its end"));
        }
        Ok(Self(pattern))
    }

    /// Whether `node` itself has this shape.
    #[must_use]
    pub fn matches(&self, node: &SyntaxNode) -> bool {
        self.0.matches(node, true, &mut Vec::new())
    }

    /// Whether `node`, or the node inside its single-child wrappers, has this shape.
    #[must_use]
    pub fn matches_through_wrappers(&self, node: &SyntaxNode) -> bool {
        self.0.matches(node, false, &mut Vec::new())
    }
}

/// Captures that a second shape reads: the scope shapes of `forbidden-node` see the `$name`
/// captures of the shape that matched the visited node (#1032).
impl Shape {
    /// What the `$name` captures hold when `node` has this shape, or `None` when it does not.
    #[must_use]
    pub fn bindings(&self, node: &SyntaxNode) -> Option<Vec<(String, String)>> {
        let mut captures = Vec::new();
        self.0.matches(node, true, &mut captures).then_some(captures)
    }

    /// The kinds of a shape `(^ (kinds …))`, which a node or a node below it has. A caller that asks one tree many times
    /// keeps the nodes of these kinds and asks [`Self::matches_sought`] of each.
    #[must_use]
    pub fn sought_kinds(&self) -> Option<&[String]> {
        match self.sought()? {
            Pattern::Node { kinds, .. } if !kinds.is_empty() => Some(kinds),
            _ => None,
        }
    }

    /// Whether `node` itself has the shape inside `(^ …)`, a `$name` already bound in `bound` keeping its value.
    #[must_use]
    pub fn matches_sought(&self, node: &SyntaxNode, bound: &[(String, String)]) -> bool {
        self.sought().is_some_and(|inner| inner.matches(node, true, &mut bound.to_vec()))
    }

    fn sought(&self) -> Option<&Pattern> {
        match &self.0 {
            Pattern::Within(inner) => Some(inner),
            _ => None,
        }
    }

    /// Whether the shape holds a `$name` capture, so that what it matches depends on `bound`.
    #[must_use]
    pub fn has_captures(&self) -> bool {
        !self.captures().is_empty()
    }

    /// What `bound` gives each capture of the shape, which is all that a match reads of `bound`.
    #[must_use]
    pub fn read_of(&self, bound: &[(String, String)]) -> Vec<Option<String>> {
        let value = |name: &str| bound.iter().find(|(held, _)| held == name).map(|(_, value)| value.clone());
        self.captures().into_iter().map(|(name, _)| value(name)).collect()
    }

    /// Whether every match with values bound is also a match with every capture free, so that a node
    /// that does not fit free fits no values. Under a `!` or a repeat, or for a name written twice,
    /// it may not be.
    #[must_use]
    pub fn fits_free_when_bound(&self) -> bool {
        let mut names = BTreeSet::new();
        self.captures().into_iter().all(|(name, tied)| !tied && names.insert(name))
    }

    fn captures(&self) -> Vec<(&str, bool)> {
        let mut found = Vec::new();
        self.0.captures(false, &mut found);
        found
    }

    /// Whether `node` has this shape, a `$name` already bound in `bound` keeping its value.
    #[must_use]
    pub fn matches_with(&self, node: &SyntaxNode, bound: &[(String, String)]) -> bool {
        self.0.matches(node, true, &mut bound.to_vec())
    }
}

struct Parser<'p> {
    chars: Vec<char>,
    at: usize,
    patterns: Option<&'p Patterns>,
}

// The cursor over the pattern text.
impl Parser<'_> {
    fn peek(&self) -> Option<char> {
        self.chars.get(self.at).copied()
    }

    fn skip_space(&mut self) {
        while self.peek().is_some_and(char::is_whitespace) {
            self.at += 1;
        }
    }

    fn take_while(&mut self, wanted: impl Fn(char) -> bool) -> String {
        let start = self.at;
        while self.peek().is_some_and(&wanted) {
            self.at += 1;
        }
        self.chars[start..self.at].iter().collect()
    }
}

// Parsing the parts of a pattern.
impl Parser<'_> {
    fn pattern(&mut self) -> Result<Pattern, String> {
        self.skip_space();
        if self.peek() != Some('(') {
            return self.leaf();
        }
        self.at += 1;
        self.skip_space();
        match self.peek() {
            Some('|') => return self.alternatives(),
            Some('^') => {
                self.at += 1;
                let inner = self.pattern()?;
                self.skip_space();
                return self.close().map(|()| Pattern::Within(Box::new(inner)));
            }
            Some('&') => return self.all(),
            Some('!') => {
                self.at += 1;
                let inner = self.pattern()?;
                self.skip_space();
                return self.close().map(|()| Pattern::Not(Box::new(inner)));
            }
            _ => {}
        }
        let kinds = self.kinds()?;
        let mut items = Vec::new();
        loop {
            self.skip_space();
            match self.peek() {
                Some(')') => {
                    self.at += 1;
                    return Ok(Pattern::Node { kinds, items });
                }
                None => return Err("a shape has an unclosed '('".to_owned()),
                Some('.') => {
                    if self.take_while(|c| c == '.') != ".." {
                        return Err("a shape gap is written '..'".to_owned());
                    }
                    items.push(Item::Gap);
                }
                Some('(') if self.chars.get(self.at + 1) == Some(&'+') => {
                    self.at += 2;
                    let inner = self.pattern()?;
                    self.skip_space();
                    self.close()?;
                    items.push(Item::Repeat(inner));
                }
                Some(_) => {
                    let pattern = self.pattern()?;
                    if self.peek() == Some('*') {
                        self.at += 1;
                        items.push(Item::Repeated(pattern));
                    } else {
                        items.push(Item::Pattern(pattern));
                    }
                }
            }
        }
    }

    fn close(&mut self) -> Result<(), String> {
        if self.peek() == Some(')') {
            self.at += 1;
            Ok(())
        } else {
            Err("a shape has an unclosed '('".to_owned())
        }
    }

    /// The shapes up to the `)` that closes the group, after its `(`.
    fn group(&mut self) -> Result<Vec<Pattern>, String> {
        self.at += 1;
        let mut shapes = Vec::new();
        loop {
            self.skip_space();
            if self.peek() == Some(')') {
                self.at += 1;
                return Ok(shapes);
            }
            if self.peek().is_none() {
                return Err("a shape has an unclosed '('".to_owned());
            }
            shapes.push(self.pattern()?);
        }
    }

    /// The shapes of `(& ...)`, after its `(`: every one must fit the node.
    fn all(&mut self) -> Result<Pattern, String> {
        let shapes = self.group()?;
        if shapes.is_empty() {
            return Err("a shape '(&' needs a shape to hold".to_owned());
        }
        Ok(Pattern::All(shapes))
    }

    /// The shapes of `(| ...)`, after its `(`.
    fn alternatives(&mut self) -> Result<Pattern, String> {
        let shapes = self.group()?;
        if shapes.is_empty() {
            return Err("a shape '(|' needs a shape to choose".to_owned());
        }
        Ok(Pattern::Alternatives(shapes))
    }

    fn leaf(&mut self) -> Result<Pattern, String> {
        let capture = if self.peek() == Some('$') {
            self.at += 1;
            let folded = self.peek() == Some('~');
            let unquote = self.peek() == Some('"');
            if unquote || folded {
                self.at += 1;
            }
            let name = self.take_while(|c| c.is_ascii_alphanumeric() || c == '_');
            if name.is_empty() {
                return Err("a shape capture '$' needs a name".to_owned());
            }
            // `$x:KIND` binds the token of that kind, as `$x KIND` would if it could be spaced
            if self.peek() == Some(':') {
                self.at += 1;
            }
            Some(Capture { name, unquote, folded })
        } else {
            None
        };
        let test = match self.peek() {
            None | Some(')' | '(') => {
                if capture.is_none() {
                    return Err("a shape has an empty atom".to_owned());
                }
                Test::Any
            }
            Some(c) if c.is_whitespace() => Test::Any,
            Some(':') if capture.is_some() => {
                self.at += 1;
                self.kinds_test()?
            }
            Some('@') => {
                self.at += 1;
                match self.take_while(char::is_alphanumeric).as_str() {
                    "chain" => Test::Chain,
                    other => return Err(format!("a shape has no '@{other}'")),
                }
            }
            Some('#') => {
                self.at += 1;
                Test::Names(self.names())
            }
            Some('!') if self.chars.get(self.at + 1) == Some(&'#') => {
                self.at += 2;
                Test::NotNames(self.names())
            }
            Some(_) => self.kinds_test()?,
        };
        Ok(Pattern::Leaf { capture, test })
    }

    /// The names `a|b` after a `#`.
    fn names(&mut self) -> BTreeSet<String> {
        let names = self.take_while(|c| c.is_alphanumeric() || c == '_' || c == '|');
        names.split('|').map(str::to_owned).collect()
    }

    fn kinds_test(&mut self) -> Result<Test, String> {
        let kinds = self.kinds()?;
        let regex = if self.peek() == Some('/') {
            if kinds.is_empty() {
                return Err("a shape regex needs a token kind before it".to_owned());
            }
            Some(Box::new(self.regex()?))
        } else {
            None
        };
        Ok(if kinds.is_empty() {
            Test::Any
        } else {
            Test::Kinds(kinds, regex)
        })
    }

    fn regex(&mut self) -> Result<JavaRegex, String> {
        self.at += 1;
        let mut pattern = String::new();
        loop {
            match self.peek() {
                None => return Err("a shape regex has no closing '/'".to_owned()),
                Some('/') => break,
                Some('\\') if self.chars.get(self.at + 1) == Some(&'/') => {
                    pattern.push('/');
                    self.at += 2;
                }
                Some(c) => {
                    pattern.push(c);
                    self.at += 1;
                }
            }
        }
        self.at += 1;
        self.patterns.map_or_else(|| JavaRegex::new(&pattern), |patterns| patterns.compiled(&pattern)).map_err(|error| error.to_string())
    }

    /// The kinds `a|'b'|c`; empty for the wildcard `_`.
    fn kinds(&mut self) -> Result<Vec<String>, String> {
        let mut kinds = Vec::new();
        loop {
            if self.peek() == Some('\'') {
                let start = self.at;
                self.at += 1;
                self.take_while(|c| c != '\'');
                if self.peek().is_none() {
                    return Err("a shape token kind has no closing quote".to_owned());
                }
                self.at += 1;
                kinds.push(self.chars[start..self.at].iter().collect());
            } else {
                let word = self.take_while(|c| c.is_ascii_alphanumeric() || c == '_');
                if word.is_empty() {
                    return Err("a shape expects a node kind".to_owned());
                }
                kinds.push(word);
            }
            if self.peek() != Some('|') {
                break;
            }
            self.at += 1;
        }
        Ok(if kinds == ["_"] { Vec::new() } else { kinds })
    }
}

/// The children of `node` that are code, not comments.
fn code(node: &SyntaxNode) -> impl Iterator<Item = &SyntaxNode> {
    node.children.iter().filter(|child| child.kind != COMMENT_KIND)
}

/// The nodes from `node` down through its single code children. A search asks this of every node below another, so it
/// makes no list.
fn wrappers(node: &SyntaxNode) -> impl Iterator<Item = &SyntaxNode> {
    std::iter::successors(Some(node), |above| {
        let mut below = code(above);
        below.next().filter(|_| below.next().is_none())
    })
}

type Captures = Vec<(String, String)>;

impl Pattern {
    /// Whether `node` fits; `exact` keeps a node pattern from looking through wrappers.
    fn matches(&self, node: &SyntaxNode, exact: bool, captures: &mut Captures) -> bool {
        match self {
            Self::Node { kinds, items } => {
                let mut candidates = wrappers(node).take(if exact { 1 } else { usize::MAX });
                candidates.any(|candidate| {
                    let mark = captures.len();
                    let fits = (kinds.is_empty() || kinds.iter().any(|kind| candidate.kind == *kind)) && {
                        let children: Vec<&SyntaxNode> = code(candidate).collect();
                        anchors_hold(items, &children) && sequence(items, &children, captures)
                    };
                    if !fits {
                        captures.truncate(mark);
                    }
                    fits
                })
            }
            Self::Leaf { capture, test } => {
                test.holds(node) && bind(capture.as_ref(), node, captures)
            }
            Self::Alternatives(shapes) => shapes
                .iter()
                .any(|shape| shape.matches(node, exact, captures)),
            Self::Within(shape) => within(shape, node, captures),
            Self::All(shapes) => {
                let mark = captures.len();
                let fits = shapes.iter().all(|shape| shape.matches(node, exact, captures));
                if !fits {
                    captures.truncate(mark);
                }
                fits
            }
            Self::Not(shape) => {
                let mark = captures.len();
                let fits = shape.matches(node, exact, captures);
                captures.truncate(mark);
                !fits
            }
        }
    }
}

fn within(shape: &Pattern, node: &SyntaxNode, captures: &mut Captures) -> bool {
    shape.matches(node, false, captures)
        || code(node).any(|child| within(shape, child, captures))
}

/// A string literal without its quotes (double or single), or a template reference without its
/// `$`; any other text as it is.
fn plain(text: &str) -> String {
    let unquoted = ['"', '\'']
        .iter()
        .find_map(|quote| text.strip_prefix(*quote).and_then(|rest| rest.strip_suffix(*quote)));
    unquoted.or_else(|| text.strip_prefix('$')).unwrap_or(text).to_owned()
}

/// The words of a name or string literal in one spelling: no verbatim `@`, no quotes, no `_` or
/// `-`, lower case.
fn fold(text: &str) -> String {
    let text = text.strip_prefix('@').unwrap_or(text);
    plain(text)
        .chars()
        .filter(|c| !matches!(c, '_' | '-' | '@'))
        .flat_map(char::to_lowercase)
        .collect()
}

fn bind(capture: Option<&Capture>, node: &SyntaxNode, captures: &mut Captures) -> bool {
    let Some(Capture { name, unquote, folded }) = capture else { return true };
    let mut text = spaced_text(node);
    if *folded {
        text = fold(&text);
    } else if *unquote {
        text = plain(&text);
    }
    match captures.iter().find(|(bound, _)| bound == name) {
        Some((_, first)) => *first == text,
        None => {
            captures.push((name.clone(), text));
            true
        }
    }
}

/// Whether the tokens and names at a fixed place fit their child: those before the first gap or repeat count from the front,
/// those after the last from the back. It searches nothing, so it runs before `sequence` searches below a child.
fn anchors_hold(items: &[Item], children: &[&SyntaxNode]) -> bool {
    let fixed = |item: &&Item| matches!(item, Item::Pattern(_));
    let head = items.iter().take_while(fixed).count();
    let tail = items[head..].iter().rev().take_while(fixed).count();
    let length = if head == items.len() { children.len() == head } else { children.len() >= head + tail };
    length
        && items[..head].iter().zip(children).all(|(item, child)| token_fits(item, child))
        && items[items.len() - tail..].iter().rev().zip(children.iter().rev()).all(|(item, child)| token_fits(item, child))
}

/// Whether `child` can fit `item`, as far as a token kind or a name alone can tell.
fn token_fits(item: &Item, child: &SyntaxNode) -> bool {
    match item {
        Item::Pattern(Pattern::Leaf { test: test @ (Test::Kinds(_, None) | Test::Names(_)), .. }) => test.holds(child),
        _ => true,
    }
}

/// Whether `items` cover all of `children`, a gap standing for any number of them.
fn sequence(items: &[Item], children: &[&SyntaxNode], captures: &mut Captures) -> bool {
    let mark = captures.len();
    let fits = match items.split_first() {
        None => children.is_empty(),
        Some((Item::Gap, rest)) => (0..=children.len()).any(|skipped| {
            let inner = captures.len();
            let fits = sequence(rest, &children[skipped..], captures);
            if !fits {
                captures.truncate(inner);
            }
            fits
        }),
        Some((Item::Repeat(pattern), rest)) => {
            let leading = children.iter().take_while(|child| pattern.matches(child, false, captures)).count();
            (1..=leading).rev().any(|taken| {
                let inner = captures.len();
                let fits = sequence(rest, &children[taken..], captures);
                if !fits {
                    captures.truncate(inner);
                }
                fits
            })
        }
        Some((Item::Pattern(pattern), rest)) => children.split_first().is_some_and(|(first, tail)| {
            pattern.matches(first, false, captures) && sequence(rest, tail, captures)
        }),
        Some((Item::Repeated(pattern), rest)) => {
            sequence(rest, children, captures)
                || children.split_first().is_some_and(|(first, tail)| {
                    pattern.matches(first, false, captures) && sequence(items, tail, captures)
                })
        }
    };
    if !fits {
        captures.truncate(mark);
    }
    fits
}

impl Test {
    fn holds(&self, node: &SyntaxNode) -> bool {
        let bottom = || wrappers(node).last().unwrap_or(node);
        match self {
            Self::Any => true,
            Self::Kinds(kinds, regex) => {
                wrappers(node).any(|n| kinds.iter().any(|kind| n.kind == *kind))
                    && regex.as_ref().is_none_or(|re| {
                        let bottom = bottom();
                        bottom.children.is_empty() && re.is_match(leaf_text(bottom))
                    })
            }
            Self::Names(names) => {
                let bottom = bottom();
                bottom.children.is_empty()
                    && !bottom.kind.starts_with('\'')
                    && names.contains(leaf_text(bottom))
            }
            Self::NotNames(names) => {
                let bottom = bottom();
                bottom.children.is_empty()
                    && CHAIN_KINDS.contains(&bottom.kind.as_str())
                    && !names.contains(leaf_text(bottom))
            }
            Self::Chain => is_chain(node),
        }
    }
}

fn is_chain(node: &SyntaxNode) -> bool {
    let tokens = leaves(node);
    let spelled = |at: usize| tokens.get(at).map(|t| t.kind.as_str());
    !tokens.is_empty()
        && spelled(0) != Some("'.'")
        && spelled(tokens.len() - 1) != Some("'.'")
        && tokens
            .iter()
            .all(|t| t.kind == "'.'" || CHAIN_KINDS.contains(&t.kind.as_str()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use ward_analysis_api::domain::ir::Span;

    fn token(kind: &str, text: &str) -> SyntaxNode {
        let mut node = SyntaxNode::leaf(kind.to_owned(), Span::new(1, 1, 1, 1, 0, 1).expect("span"));
        node.fields.insert("text", text.to_owned());
        node
    }

    fn node(kind: &str, children: Vec<SyntaxNode>) -> SyntaxNode {
        let mut parent = token(kind, "");
        parent.fields.clear();
        parent.children = children.into();
        parent
    }

    fn name(text: &str) -> SyntaxNode {
        node("expression", vec![token("NON_KEYWORD_IDENTIFIER", text)])
    }

    fn binary(left: SyntaxNode, operator: &str, right: SyntaxNode) -> SyntaxNode {
        let operator = node("op", vec![token(&format!("'{operator}'"), operator)]);
        node("expression", vec![left, operator, right])
    }

    fn holds(shape: &str, tree: &SyntaxNode) -> bool {
        Shape::parse(shape).expect("shape").matches(tree)
    }

    #[test]
    fn an_operator_is_a_token_child_and_not_characters_in_a_string() {
        let compare = "(expression _ (op '=='|'!=') _)";
        assert!(holds(compare, &binary(name("a"), "==", name("b"))));
        assert!(holds(compare, &binary(name("a"), "!=", name("b"))));
        assert!(!holds(compare, &binary(name("a"), "<", name("b"))));
        let text = node("expression", vec![token("STRING_LITERAL", "\"a == b\"")]);
        assert!(!holds(compare, &text));
        let call = node("expression", vec![name("a"), token("STRING_LITERAL", "\"==\"")]);
        assert!(!holds(compare, &call));
    }

    #[test]
    fn a_comment_between_the_children_is_not_a_child() {
        let comment = token("comment", "// ==");
        let tree = node(
            "expression",
            vec![name("a"), comment, node("op", vec![token("'=='", "==")]), name("b")],
        );
        assert!(holds("(expression _ (op '==') _)", &tree));
        assert!(!holds("(expression _ _ _ _)", &tree));
    }

    #[test]
    fn a_wrapper_is_matched_through() {
        let literal = node("expression", vec![node("literalExpression", vec![token("'true'", "true")])]);
        assert!(holds("(expression 'true')", &literal));
        assert!(holds("(expression literalExpression)", &literal));
        assert!(!holds("(expression 'false')", &literal));
    }

    #[test]
    fn a_name_is_an_identifier_token_spelled_so_and_a_string_with_that_spelling_is_not() {
        let call = |callee: SyntaxNode| node("call", vec![callee, token("'('", "("), token("')'", ")")]);
        let shape = "(call #unwrap '(' ')')";
        assert!(holds(shape, &call(name("unwrap"))));
        assert!(!holds(shape, &call(name("unwrap_or"))));
        let literal = node("expression", vec![token("STRING_LITERAL", "\"unwrap\"")]);
        assert!(!holds(shape, &call(literal)));
        assert!(holds("(call #unwrap|expect '(' ')')", &call(name("expect"))));
    }

    #[test]
    fn a_regex_reads_one_token_of_its_kind_only() {
        let literal = node("expression", vec![token("INTEGER_LITERAL", "0x1F_a")]);
        assert!(holds("INTEGER_LITERAL/^0x/", &literal));
        assert!(!holds("INTEGER_LITERAL/^0b/", &literal));
        let string = node("expression", vec![token("STRING_LITERAL", "\"0x1\"")]);
        assert!(!holds("INTEGER_LITERAL/0x/", &string));
        let sum = node("expression", vec![name("a"), token("'+'", "+"), name("b")]);
        assert!(!holds("INTEGER_LITERAL/a/", &sum));
    }

    #[test]
    fn a_capture_must_meet_the_same_tokens_again() {
        let same = binary(name("x"), "-", name("x"));
        let other = binary(name("x"), "-", name("y"));
        assert!(holds("(expression $a _ $a)", &same));
        assert!(!holds("(expression $a _ $a)", &other));
    }

    #[test]
    fn a_quoted_capture_meets_a_name_and_the_string_with_its_spelling() {
        let pair = |left: SyntaxNode, right: SyntaxNode| node("case", vec![left, right]);
        let text = || node("expression", vec![token("STRING_LITERAL", "\"a\"")]);
        assert!(holds("(case $\"x $\"x)", &pair(token("NAME", "a"), text())));
        assert!(!holds("(case $\"x $\"x)", &pair(name("b"), text())));
        assert!(!holds("(case $x $x)", &pair(token("NAME", "a"), text())));
        let reference = node("expression", vec![token("LineStrRef", "$a")]);
        assert!(holds("(case $\"x $\"x)", &pair(name("a"), reference)));
    }

    #[test]
    fn a_folded_capture_meets_the_same_words_in_another_spelling() {
        let pair = |left: SyntaxNode, right: SyntaxNode| node("case", vec![left, right]);
        let text = |value: &str| token("STRING", value);
        assert!(holds("(case $~x $~x)", &pair(token("NAME", "_Pass_Word"), text("\"pass-word\""))));
        assert!(holds("(case $~x $~x)", &pair(token("NAME", "@Key"), text("@\"KEY\""))));
        assert!(!holds("(case $~x $~x)", &pair(token("NAME", "Key"), text("\"keys\""))));
        assert!(!holds("(case $x $x)", &pair(token("NAME", "Key"), text("\"key\""))));
    }

    #[test]
    fn a_capture_may_name_the_kind_of_what_it_binds() {
        let pair = |left: SyntaxNode, right: SyntaxNode| binary(left, "<", right);
        let number = |text: &str| node("expression", vec![token("INTEGER_LITERAL", text)]);
        let shape = "(expression $a:INTEGER_LITERAL '<' $a)";
        assert!(holds(shape, &pair(number("1"), number("1"))));
        assert!(!holds(shape, &pair(number("1"), number("2"))));
        assert!(!holds(shape, &pair(name("a"), name("a"))));
    }

    #[test]
    fn a_capture_names_the_kind_it_binds_after_a_colon() {
        let pair = |left: SyntaxNode, right: SyntaxNode| node("case", vec![left, token("','", ","), right]);
        let text = |value: &str| token("STRING", value);
        assert!(holds("(case $\"x:NAME ',' $\"x:STRING)", &pair(token("NAME", "a"), text("'a'"))));
        assert!(holds("(case $\"x:NAME ',' $\"x:STRING)", &pair(token("NAME", "a"), text("\"a\""))));
        assert!(!holds("(case $\"x:NAME ',' $\"x:STRING)", &pair(token("NAME", "a"), text("\"b\""))));
        assert!(!holds("(case $x:NAME ',' $x:NAME)", &pair(token("NAME", "a"), text("\"a\""))));
    }

    #[test]
    fn a_chain_is_names_joined_by_dots() {
        let field = node(
            "expression",
            vec![name("self"), token("'.'", "."), token("NON_KEYWORD_IDENTIFIER", "x")],
        );
        assert!(holds("(expression @chain '==' _)", &binary(field.clone(), "==", name("y"))));
        assert!(holds("(expression _ '==' @chain)", &binary(name("y"), "==", field)));
        let call = node("expression", vec![name("f"), token("'('", "("), token("')'", ")")]);
        assert!(!holds("(expression @chain '==' _)", &binary(call, "==", name("y"))));
        let text = node("expression", vec![token("STRING_LITERAL", "\"a\"")]);
        assert!(!holds("@chain", &text));
    }

    #[test]
    fn a_gap_stands_for_any_number_of_children() {
        let sum = node(
            "call",
            vec![name("f"), token("'('", "("), name("a"), token("','", ","), name("b"), token("')'", ")")],
        );
        assert!(holds("(call #f '(' .. ')')", &sum));
        assert!(holds("(call .. ')')", &sum));
        assert!(!holds("(call #f '(' .. '}')", &sum));
        assert!(holds("(call .. #a .. ')')", &sum));
        assert!(holds("(call .. #b .. ')')", &sum));
        assert!(!holds("(call .. #c .. ')')", &sum));
    }

    #[test]
    fn a_negation_matches_a_node_without_the_shape() {
        let block = |inner: Vec<SyntaxNode>| {
            let mut children = vec![token("'{'", "{")];
            children.extend(inner);
            children.push(token("'}'", "}"));
            node("block", children)
        };
        let shape = "(block '{' (! (^ #e)) '}')";
        assert!(holds(shape, &block(vec![node("list", vec![name("x")])])));
        assert!(!holds(shape, &block(vec![node("list", vec![name("e")])])));
        assert!(!holds(shape, &block(vec![])));
    }

    #[test]
    fn a_conjunction_needs_every_shape() {
        let call = node("call", vec![name("f"), node("args", vec![name("secret")])]);
        assert!(holds("(& (call #f ..) (^ #secret))", &call));
        assert!(!holds("(& (call #g ..) (^ #secret))", &call));
        assert!(!holds("(& (call #f ..) (^ #other))", &call));
        assert!(holds("(& (call #f ..) (! (^ #other)))", &call));
    }

    #[test]
    fn a_token_at_a_fixed_place_is_compared_before_the_search_below() {
        // each level searches all below it: without the tokens first this takes time of the fourth power of the depth
        let chain = |last: &str| {
            (0..400).fold(name("a"), |inner, level| {
                let method = if level == 399 { last } else { "other" };
                node("expression", vec![inner, token("'.'", "."), token("NON_KEYWORD_IDENTIFIER", method)])
            })
        };
        let shape = "(expression (^ (expression (^ (expression (^ (expression (^ (expression #a)) '.' #new)) '.' #append)) '.' #truncate)) '.' #open)";
        let started = std::time::Instant::now();
        assert!(!holds(shape, &chain("other")));
        assert!(!holds(shape, &chain("open")));
        assert!(started.elapsed().as_secs() < 30);
    }

    #[test]
    fn the_tokens_at_both_ends_are_compared_with_the_children_there() {
        let call = node("call", vec![name("f"), token("'('", "("), name("a"), token("','", ","), name("b"), token("')'", ")")]);
        assert!(holds("(call #f '(' .. ')')", &call));
        assert!(holds("(call #f .. #b ')')", &call));
        assert!(holds("(call .. #a .. #b ')')", &call));
        assert!(!holds("(call #g .. ')')", &call));
        assert!(!holds("(call .. #a ')')", &call));
        assert!(!holds("(call #f '(' #a ')')", &call));
        assert!(!holds("(call #f '(' _ ',' _ ')' ')')", &call));
        assert!(holds("(call #f '(' (+ (expression _)) .. ')')", &call));
    }

    #[test]
    fn a_repeat_stands_for_one_or_more_children_with_the_shape() {
        let class = |members: Vec<SyntaxNode>| {
            let mut children = vec![token("'{'", "{")];
            children.extend(members);
            children.push(token("'}'", "}"));
            node("tail", children)
        };
        let member = |first: &str| node("element", vec![name(first), name("m")]);
        let shape = "(tail '{' (+ (element #static ..)) '}')";
        assert!(holds(shape, &class(vec![member("static")])));
        assert!(holds(shape, &class(vec![member("static"), member("static")])));
        assert!(!holds(shape, &class(vec![])));
        assert!(!holds(shape, &class(vec![member("static"), member("other")])));
        assert!(!holds(shape, &class(vec![member("other"), member("static")])));
    }

    #[test]
    fn alternatives_and_a_search_below_the_node_name_what_a_node_may_hold() {
        let attr = node(
            "attr",
            vec![
                token("'#'", "#"),
                node("args", vec![name("dead_code"), token("','", ","), name("reason")]),
            ],
        );
        assert!(holds("(attr .. (^ #reason))", &attr));
        assert!(!holds("(attr .. (^ #other))", &attr));
        assert!(holds("(attr (| '#' '!') ..)", &attr));
        assert!(!holds("(attr (| '!' '?') ..)", &attr));
        let string = node("attr", vec![node("args", vec![token("STRING_LITERAL", "\"reason\"")])]);
        assert!(!holds("(attr (^ #reason))", &string));
    }

    #[test]
    fn the_visited_node_is_not_looked_through_but_the_nodes_inside_it_are() {
        let outer = node("expression", vec![token("'true'", "true")]);
        assert!(holds("(expression 'true')", &outer));
        let wrapper = node("statement", vec![outer]);
        assert!(!holds("(expression 'true')", &wrapper));
        assert!(Shape::parse("(expression 'true')").expect("shape").matches_through_wrappers(&wrapper));
    }

    #[test]
    fn a_repeated_item_stands_for_any_number_of_siblings() {
        let member = |text: &str| node("trailer", vec![token("'.'", "."), token("NAME", text)]);
        let call = node("trailer", vec![token("'('", "("), token("')'", ")")]);
        let chain = |members: Vec<SyntaxNode>| {
            let mut children = vec![token("NAME", "os")];
            children.extend(members);
            children.push(call.clone());
            node("atom_expr", children)
        };
        let shape = "(atom_expr #os (trailer '.' _)* (trailer '(' ')'))";
        assert!(holds(shape, &chain(vec![])));
        assert!(holds(shape, &chain(vec![member("path")])));
        assert!(holds(shape, &chain(vec![member("path"), member("join")])));
        let bare = node("atom_expr", vec![token("NAME", "os"), member("path")]);
        assert!(!holds(shape, &bare));
    }

    #[test]
    fn a_negated_name_is_an_identifier_with_another_spelling() {
        let call = |callee: SyntaxNode| node("call", vec![callee, token("'('", "("), token("')'", ")")]);
        let shape = "(call !#tuple|frozenset '(' ')')";
        assert!(holds(shape, &call(name("dict"))));
        assert!(!holds(shape, &call(name("tuple"))));
        assert!(!holds(shape, &call(name("frozenset"))));
        let literal = node("expression", vec![token("STRING", "\"dict\"")]);
        assert!(!holds(shape, &call(literal)));
    }

    #[test]
    fn a_shape_fits_free_when_bound_only_with_each_capture_once_and_untied() {
        let fits = |text: &str| Shape::parse(text).expect("shape").fits_free_when_bound();
        assert!(fits("(call $a (^ (args $b)))"));
        assert!(fits("(call #f)"));
        for text in ["(call $a $a)", "(call (! (args $a)))", "(call (+ (args $a)))", "(call (args $a)*)", "(| (call $a) (args $a))"] {
            assert!(!fits(text), "{text}");
        }
    }

    #[test]
    fn a_malformed_shape_is_refused_with_its_reason() {
        for text in ["(", "(expression", "(|)", "(^ )", "(! )", "(&)", "(a (+ ))", "$", "@word", "'a", "(_ x/(/)"] {
            assert!(Shape::parse(text).is_err(), "{text}");
        }
        assert!(Shape::parse("(expression)) ").is_err());
    }
}
