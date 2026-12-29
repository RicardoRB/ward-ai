//! Calls that validate a value, and the sites that show where the validated value is used.

use super::super::syntax::{is_identifier, text, tokens as syntax_tokens};
use super::charset::is_plain_pattern;
use super::imports::Aliases;
use super::tokens::{self, Call, Range};
use std::cell::RefCell;
use std::collections::HashSet;
use std::rc::Rc;
use ward_analysis_api::domain::ir::{FlowSite, FlowSiteKind, Span, SyntaxNode};

const OTHER_BODIES: [&str; 6] = [
    "funcdef",
    "classdef",
    "decorated",
    "async_funcdef",
    "lambdef",
    "lambdef_nocond",
];
const KEYWORDS: [(&str, [&str; 2]); 1] =
    [("url_has_allowed_host_and_scheme", ["url", "allowed_hosts"])];

/// A call whose argument a guard validates: what to look for in the code that follows.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GuardUse {
    pub name: String,
    pub qualifier: String,
    pub receiver: Option<String>,
    pub arity: usize,
    pub tokens: Vec<String>,
}

/// The guarded regions a body is inside of, and what each validates.
pub struct Validated {
    imports: Aliases,
    patterns: HashSet<String>,
    owner: String,
    functions: HashSet<String>,
    regions: Vec<Vec<GuardUse>>,
}

/// The validated sites of a body, shared between the lowering and the site recorder.
#[derive(Clone)]
pub struct SharedValidated(pub Rc<RefCell<Validated>>);

impl SharedValidated {
    pub fn new(
        imports: Aliases,
        owner: &str,
        functions: HashSet<String>,
        patterns: HashSet<String>,
    ) -> Self {
        Self(Rc::new(RefCell::new(Validated {
            imports,
            patterns,
            owner: owner.to_owned(),
            functions,
            regions: Vec::new(),
        })))
    }

    pub fn enter(&self, uses: Vec<GuardUse>) {
        self.0.borrow_mut().regions.push(uses);
    }

    pub fn leave(&self) {
        self.0.borrow_mut().regions.pop();
    }

    pub fn receiver_of(&self, qualifier: &str) -> Option<String> {
        self.0.borrow().receiver_of(qualifier)
    }

    pub fn own(&self, qualifier: &str, name: &str) -> Option<String> {
        self.0.borrow().own(qualifier, name)
    }

    pub fn guard_use(
        &self,
        callee: &str,
        index: usize,
        arity: usize,
        words: &[String],
    ) -> Option<GuardUse> {
        self.0.borrow().guard_use(callee, index, arity, words)
    }

    /// The use of a value that a `fullmatch` of a plain pattern validates, for the call `call`
    /// written in `all`.
    pub fn charset_use(&self, call: &Call, all: &[String]) -> Option<GuardUse> {
        self.0.borrow().charset_use(call, all)
    }

    /// Adds a site for every use of a validated value inside `node`.
    pub fn add(&self, node: &SyntaxNode, found: &mut Vec<FlowSite>) {
        self.0.borrow().validated(node, found);
    }
}

fn is_qualified(word: &str) -> bool {
    let mut chars = word.chars();
    chars
        .next()
        .is_some_and(|c| c.is_ascii_alphabetic() || c == '_')
        && chars.all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '.')
}

impl Validated {
    fn receiver_of(&self, qualifier: &str) -> Option<String> {
        if !is_qualified(qualifier) {
            return None;
        }
        let dot = qualifier.find('.');
        let root = dot.map_or(qualifier, |at| &qualifier[..at]);
        let module = self.imports.get(root)?;
        Some(dot.map_or_else(
            || module.clone(),
            |at| format!("{module}{}", &qualifier[at..]),
        ))
    }

    fn own(&self, qualifier: &str, name: &str) -> Option<String> {
        let usable =
            !self.owner.is_empty() && qualifier.is_empty() && self.functions.contains(name);
        usable.then(|| self.owner.clone())
    }

    fn guard_use(
        &self,
        callee: &str,
        index: usize,
        arity: usize,
        words: &[String],
    ) -> Option<GuardUse> {
        let dot = callee.rfind('.');
        let qualifier = dot.map_or("", |at| &callee[..at]);
        let bare = dot.map_or(callee, |at| &callee[at + 1..]);
        let imported = if qualifier.is_empty() {
            self.imports.get(bare)
        } else {
            None
        };
        if let Some(imported) = imported {
            let last = imported.rfind('.');
            let module = &imported[..last.unwrap_or(0)];
            let member = &imported[last.map_or(0, |at| at + 1)..];
            return (!module.is_empty()).then(|| GuardUse {
                name: format!("host:{member}@{index}"),
                qualifier: String::new(),
                receiver: Some(module.to_owned()),
                arity,
                tokens: words.to_vec(),
            });
        }
        let receiver = self
            .receiver_of(qualifier)
            .or_else(|| self.own(qualifier, bare))?;
        Some(GuardUse {
            name: format!("host:{bare}@{index}"),
            qualifier: qualifier.to_owned(),
            receiver: Some(receiver),
            arity,
            tokens: words.to_vec(),
        })
    }

    /// `re.fullmatch(pattern, value)` or `PATTERN.fullmatch(value)` with a pattern whose text holds
    /// no separator, no dot and no backslash: a value that matches it in full is one name.
    fn charset_use(&self, call: &Call, all: &[String]) -> Option<GuardUse> {
        let words_of = |position: usize| call.arguments.get(position).map(|range| &all[range.from..range.to]);
        let plain_keyword = |position: usize| words_of(position).is_some_and(|words| words.iter().any(|word| word == "="));
        let imported = call.callee == "re.fullmatch" && self.imports.get("re").is_some_and(|module| module == "re")
            || self.imports.get(&call.callee).is_some_and(|target| target == "re.fullmatch");
        let value = if imported {
            let pattern = words_of(0)?;
            (pattern.len() == 1 && is_plain_pattern(&pattern[0]) && !plain_keyword(0) && !plain_keyword(1)).then_some(1)?
        } else {
            let (name, method) = call.callee.rsplit_once('.')?;
            (method == "fullmatch" && self.patterns.contains(name) && !plain_keyword(0)).then_some(0)?
        };
        let tokens = words_of(value)?.to_vec();
        has_identifier(&tokens).then(|| GuardUse {
            name: "charset-match".to_owned(),
            qualifier: String::new(),
            receiver: None,
            arity: call.arguments.len(),
            tokens,
        })
    }

    fn validated(&self, node: &SyntaxNode, found: &mut Vec<FlowSite>) {
        if self.regions.is_empty() || OTHER_BODIES.contains(&node.kind.as_str()) {
            return;
        }
        let nodes = syntax_tokens(node);
        let texts: Vec<String> = nodes.iter().map(|token| text(token).to_owned()).collect();
        for region in self.regions.iter().rev() {
            for used in region {
                found.extend(occurrences(used, &nodes, &texts));
            }
        }
    }
}

fn occurrences(used: &GuardUse, nodes: &[&SyntaxNode], texts: &[String]) -> Vec<FlowSite> {
    let size = used.tokens.len();
    let mut found = Vec::new();
    let mut from = 0;
    while from + size <= texts.len() {
        let attribute = from > 0 && texts[from - 1] == ".";
        if !attribute && texts[from..from + size] == used.tokens[..] {
            found.push(site(
                used,
                tokens::span(nodes, Range::new(from, from + size)),
            ));
        }
        from += 1;
    }
    found
}

fn site(used: &GuardUse, span: Span) -> FlowSite {
    FlowSite {
        kind: FlowSiteKind::Validated,
        name: used.name.clone().into(),
        qualifier: used.qualifier.clone().into(),
        receiver_type: used.receiver.clone().map(Into::into),
        annotations: vec![format!("ward:arity:{}", used.arity)].into(),
        arguments: vec![span].into(),
        span,
    }
}

/// The site of a comparison, when the node compares its operands.
#[must_use]
pub fn comparison(node: &SyntaxNode) -> Option<FlowSite> {
    if node.kind != "comparison" || !node.children.iter().any(|child| child.kind == "comp_op") {
        return None;
    }
    Some(FlowSite {
        kind: FlowSiteKind::Validated,
        name: "comparison".into(),
        qualifier: Default::default(),
        receiver_type: None,
        annotations: Default::default(),
        arguments: node
            .children
            .iter()
            .filter(|child| child.kind != "comp_op")
            .map(|child| child.span)
            .collect(),
        span: node.span,
    })
}

/// An argument of a validating call: which parameter it is and where its value is.
pub struct Argument {
    pub index: usize,
    pub value: Range,
}

/// The argument at `position`: a positional one, or a keyword one of a known validator.
pub fn argument(
    words: &[String],
    call: &Call,
    position: usize,
    positional: usize,
) -> Option<Argument> {
    let written = call.arguments[position];
    if position < positional {
        return Some(Argument {
            index: position,
            value: written,
        });
    }
    let bare = call.callee.rsplit('.').next().unwrap_or("");
    let parameters = KEYWORDS
        .iter()
        .find(|(name, _)| *name == bare)
        .map(|(_, names)| names);
    let keyword = written.to - written.from > 2 && words[written.from + 1] == "=";
    let index = if keyword {
        parameters.and_then(|names| names.iter().position(|name| *name == words[written.from]))?
    } else {
        return None;
    };
    Some(Argument {
        index,
        value: Range::new(written.from + 2, written.to),
    })
}

/// The calls a condition needs to be true for a guarded block to run.
pub fn inside(words: &[String]) -> Vec<Call> {
    let all = Range::new(0, words.len());
    if words.is_empty() || tokens::has(words, all, "or") {
        return Vec::new();
    }
    tokens::split(words, all, "and")
        .into_iter()
        .filter_map(|conjunct| tokens::call(words, conjunct))
        .collect()
}

/// The calls a condition needs to be false for the code after it to run.
pub fn past(words: &[String]) -> Vec<Call> {
    let all = Range::new(0, words.len());
    if words.is_empty() || tokens::has(words, all, "and") {
        return Vec::new();
    }
    tokens::split(words, all, "or")
        .into_iter()
        .filter_map(|disjunct| negated(words, disjunct))
        .collect()
}

fn negated(words: &[String], disjunct: Range) -> Option<Call> {
    if disjunct.to - disjunct.from > 1 && words[disjunct.from] == "not" {
        tokens::call(words, Range::new(disjunct.from + 1, disjunct.to))
    } else {
        None
    }
}

/// How many leading arguments are positional.
pub fn positional(words: &[String], call: &Call) -> usize {
    let mut count = 0;
    for argument in &call.arguments {
        if words[argument.from].starts_with('*') || tokens::has(words, *argument, "=") {
            break;
        }
        count += 1;
    }
    count
}

/// Whether `word` is an identifier, for callers that filter guard uses.
pub fn has_identifier(words: &[String]) -> bool {
    words.iter().any(|word| is_identifier(word))
}

/// The site of a condition whose only use is to choose between two string literals: what the
/// condition reads never becomes part of the value.
#[must_use]
pub fn literal_choice(condition: Span) -> FlowSite {
    FlowSite {
        kind: FlowSiteKind::Validated,
        name: "literal-choice".into(),
        qualifier: Default::default(),
        receiver_type: None,
        annotations: Default::default(),
        arguments: vec![condition].into(),
        span: condition,
    }
}

/// The site of the condition of `'a' if condition else 'b'`, when the node is that expression
/// with two plain string literals.
#[must_use]
pub fn ternary(node: &SyntaxNode) -> Option<FlowSite> {
    let [yes, keyword, condition, other, no] = node.children.as_slice() else {
        return None;
    };
    let is_choice = node.kind == "test"
        && text(keyword) == "if"
        && text(other) == "else"
        && is_literal(yes)
        && is_literal(no);
    is_choice.then(|| literal_choice(condition.span))
}

fn is_literal(node: &SyntaxNode) -> bool {
    let all = syntax_tokens(node);
    all.len() == 1
        && text(all[0])
            .trim_start_matches(['r', 'R', 'u', 'U'])
            .starts_with(['"', '\''])
}

/// The site of the key of a lookup in a fixed collection: the lookup gives a value of the
/// collection (or a literal default), so the key never becomes part of the result.
#[must_use]
pub fn fixed_lookup(span: Span, keys: Vec<Span>) -> FlowSite {
    FlowSite {
        kind: FlowSiteKind::Validated,
        name: "fixed-lookup".into(),
        qualifier: Default::default(),
        receiver_type: None,
        annotations: Default::default(),
        arguments: keys.into(),
        span,
    }
}
