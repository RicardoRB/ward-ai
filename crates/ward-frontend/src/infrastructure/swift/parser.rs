//! A recursive-descent parser that walks the rules of `SwiftParser.g4`.
//!
//! Where ANTLR predicts an alternative with its adaptive lookahead, this parser backtracks: each
//! rule returns every position where it can end, in the order of preference, with the first
//! parse that ends there. A choice prefers the earlier alternative, and a loop or an optional part
//! prefers to read more, so the first parse that reaches the end of the file is the one ANTLR
//! chooses. Results are memoized per rule and position. The decisions that `SwiftQuickPrediction`
//! takes without lookahead are taken the same way here, with no other alternative tried.

use super::grammar::{E, Grammar, grammar};
use super::lookahead::{
    Stream, expression_statement, generic_arguments_open, line_break_before, operator, predicate,
};
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

/// A child of a rule node: a default-channel token by position, or a rule.
#[derive(Clone)]
pub(crate) enum Node {
    Tok(usize),
    Rule(Rc<RuleNode>),
}

/// A rule that read the tokens from `start` up to, not including, `end`.
pub(crate) struct RuleNode {
    pub(crate) rule: usize,
    pub(crate) start: usize,
    pub(crate) end: usize,
    pub(crate) children: Vec<Node>,
}

/// The children read so far, last first.
type Chain = Option<Rc<Link>>;

struct Link {
    node: Node,
    previous: Chain,
}

fn push(chain: &Chain, node: Node) -> Chain {
    Some(Rc::new(Link { node, previous: chain.clone() }))
}

fn to_vec(chain: &Chain) -> Vec<Node> {
    let mut out = Vec::new();
    let mut at = chain.as_ref();
    while let Some(link) = at {
        out.push(link.node.clone());
        at = link.previous.as_ref();
    }
    out.reverse();
    out
}

/// Ends with the children that reach them, each end once, best first.
#[derive(Default)]
struct Outs {
    list: Vec<(usize, Chain)>,
    seen: HashSet<usize>,
}

impl Outs {
    fn add(&mut self, end: usize, chain: Chain) {
        if self.seen.insert(end) {
            self.list.push((end, chain));
        }
    }
}

type Results = Rc<[Rc<RuleNode>]>;

/// How deep rules may nest before the parse gives up, well below what the parser thread's stack
/// holds.
const MAX_DEPTH: usize = 40_000;

/// The rules `SwiftQuickPrediction` decides for.
struct Special {
    generic_arguments: usize,
    function_result: usize,
    declaration: usize,
    branch: usize,
    statements: [usize; 2],
    postfix: [usize; 3],
}

/// Why a parse failed.
pub(crate) enum Failure {
    /// The position of the furthest token the parser tried to read.
    Syntax(usize),
    /// Rules nested deeper than the parser allows, at this position.
    TooDeep(usize),
    /// The embedded grammar does not read.
    Grammar,
}

pub(crate) struct Parser<'s> {
    grammar: &'static Grammar,
    stream: &'s Stream,
    kinds: Vec<u32>,
    memo: HashMap<(usize, usize, usize), Results>,
    active: HashSet<(usize, usize, usize)>,
    furthest: usize,
    depth: usize,
    too_deep: Option<usize>,
    special: Special,
}

// Building the parser.
impl<'s> Parser<'s> {
    pub(crate) fn new(stream: &'s Stream) -> Result<Self, Failure> {
        let grammar = grammar().ok_or(Failure::Grammar)?;
        let kinds = stream
            .on
            .iter()
            .map(|&i| grammar.tokens.get(&stream.all[i].kind).copied().unwrap_or(u32::MAX))
            .collect();
        let rule = |name| grammar.rule(name);
        let special = Special {
            generic_arguments: rule("generic_argument_clause"),
            function_result: rule("function_result"),
            declaration: rule("declaration"),
            branch: rule("branch_statement"),
            statements: [rule("statement"), rule("statement__next")],
            postfix: [
                rule("postfix_expression"),
                rule("postfix_expression__next"),
                rule("postfix_expression__condition"),
            ],
        };
        Ok(Self {
            grammar,
            stream,
            kinds,
            memo: HashMap::new(),
            active: HashSet::new(),
            furthest: 0,
            depth: 0,
            too_deep: None,
            special,
        })
    }

    /// The grammar this parser reads.
    pub(crate) fn grammar(&self) -> &'static Grammar {
        self.grammar
    }

    /// The tree of `top_level` over the whole stream.
    pub(crate) fn parse(mut self) -> Result<Rc<RuleNode>, Failure> {
        let top = self.grammar.rule("top_level");
        let last = self.stream.on.len();
        let results = self.rule(top, 0, 0);
        if let Some(position) = self.too_deep {
            return Err(Failure::TooDeep(position));
        }
        results
            .iter()
            .find(|node| node.end == last)
            .cloned()
            .ok_or(Failure::Syntax(self.furthest.min(last - 1)))
    }

    /// The parses of `rule` at `p`, in a call of precedence `prec` (0 from outside the rule).
    fn rule(&mut self, rule: usize, p: usize, prec: usize) -> Results {
        let key = (rule, p, prec);
        if let Some(found) = self.memo.get(&key) {
            return found.clone();
        }
        if self.too_deep.is_some() || !self.active.insert(key) {
            return Rc::from([]);
        }
        self.depth += 1;
        if self.depth > MAX_DEPTH {
            self.too_deep = Some(p);
        }
        let definition = &self.grammar.rules[rule];
        let mut outs = Outs::default();
        let choice = self.rule_choice(rule, p);
        self.alternatives(&definition.alts, choice, p, &None, &mut outs);
        let mut results = Vec::new();
        let mut seen = HashSet::new();
        let mut visited = HashSet::new();
        let left_recursive = !definition.suffixes.is_empty();
        for (end, chain) in outs.list {
            if !left_recursive && !self.can_follow(rule, end) {
                continue;
            }
            let node = Rc::new(RuleNode { rule, start: p, end, children: to_vec(&chain) });
            if left_recursive {
                self.extend((rule, prec), node, &mut results, &mut seen, &mut visited);
            } else {
                results.push(node);
            }
        }
        self.depth -= 1;
        self.active.remove(&key);
        let results: Results = results.into();
        self.memo.insert(key, results.clone());
        results
    }

    /// Reads the suffix alternatives of a left-recursive rule after `node`, each one nesting the
    /// node so far as its first child, as ANTLR's left-recursion rewrite does.
    fn extend(
        &mut self,
        (rule, prec): (usize, usize),
        node: Rc<RuleNode>,
        results: &mut Vec<Rc<RuleNode>>,
        seen: &mut HashSet<usize>,
        visited: &mut HashSet<usize>,
    ) {
        let q = node.end;
        if !visited.insert(q) {
            return;
        }
        let definition = &self.grammar.rules[rule];
        let mut outs = Outs::default();
        let start = push(&None, Node::Rule(node.clone()));
        for (suffix, &level) in definition.suffixes.iter().zip(&definition.precedence) {
            if level >= prec {
                self.element(suffix, q, &start, &mut outs);
            }
        }
        for (end, chain) in outs.list {
            if end > q {
                let next =
                    Rc::new(RuleNode { rule, start: node.start, end, children: to_vec(&chain) });
                self.extend((rule, prec), next, results, seen, visited);
            }
        }
        // a call on the same line always continues the postfix expression
        let enter = self.special.postfix.contains(&rule)
            && self.stream.lt(q, 1).kind == "'('"
            && !line_break_before(self.stream, q);
        if !enter && self.can_follow(rule, q) && seen.insert(q) {
            results.push(node);
        }
    }

    /// Whether the token at `end` can follow `rule`; past the last token anything can.
    fn can_follow(&self, rule: usize, end: usize) -> bool {
        self.kinds.get(end).is_none_or(|&kind| {
            self.grammar.follow[rule].get(kind as usize).copied().unwrap_or(false)
        })
    }
}

// Grammar elements.
impl<'s> Parser<'s> {
    /// The alternative of a rule that `SwiftQuickPrediction` picks without lookahead.
    fn rule_choice(&self, rule: usize, p: usize) -> Option<usize> {
        let alts = &self.grammar.rules[rule].alts;
        if self.special.statements.contains(&rule) && !expression_statement(self.stream, p) {
            let wanted = if matches!(self.stream.lt(p, 1).text.as_str(), "if" | "switch") {
                self.special.branch
            } else if self.stream.lt(p, 1).line == self.stream.lt(p, 2).line {
                self.special.declaration
            } else {
                return None;
            };
            return alts.iter().position(|alt| first_call(alt) == Some(wanted));
        }
        self.two_way_choice(alts, p)
    }

    /// Of two alternatives, the one that starts with generic arguments when they open here, or
    /// with a function result when `->` follows.
    fn two_way_choice(&self, alts: &[E], p: usize) -> Option<usize> {
        if alts.len() != 2 {
            return None;
        }
        alts.iter().position(|alt| self.forced(first_call(alt), p))
    }

    fn forced(&self, call: Option<usize>, p: usize) -> bool {
        match call {
            Some(rule) if rule == self.special.generic_arguments => {
                generic_arguments_open(self.stream, p)
            }
            Some(rule) if rule == self.special.function_result => {
                operator(self.stream, p, "->")
            }
            _ => false,
        }
    }

    fn alternatives(
        &mut self,
        alts: &[E],
        choice: Option<usize>,
        p: usize,
        chain: &Chain,
        outs: &mut Outs,
    ) {
        match choice {
            Some(index) => self.element(&alts[index], p, chain, outs),
            None => {
                for alt in alts {
                    self.element(alt, p, chain, outs);
                }
            }
        }
    }

    fn element(&mut self, e: &E, p: usize, chain: &Chain, outs: &mut Outs) {
        if self.too_deep.is_some() {
            return;
        }
        match e {
            E::Tok(kind) => {
                self.furthest = self.furthest.max(p);
                if self.kinds.get(p) == Some(kind) {
                    outs.add(p + 1, push(chain, Node::Tok(p)));
                }
            }
            E::Rule(rule) => self.call(*rule, 0, p, chain, outs),
            E::Prec(rule, prec) => self.call(*rule, *prec, p, chain, outs),
            E::Seq(items) => self.sequence(items, p, chain, outs),
            E::Alt(alts) => {
                let choice = self.two_way_choice(alts, p);
                self.alternatives(alts, choice, p, chain, outs);
            }
            E::Opt(item) => {
                self.element(item, p, chain, outs);
                if !self.forced(first_call(item), p) {
                    outs.add(p, chain.clone());
                }
            }
            E::Star(item) => self.star(item, p, chain, outs, &mut HashSet::new()),
            E::Plus(item) => {
                let mut first = Outs::default();
                self.element(item, p, chain, &mut first);
                let mut visited = HashSet::new();
                for (q, next) in first.list {
                    self.star(item, q, &next, outs, &mut visited);
                }
            }
            E::Pred(text) => {
                if predicate(text, self.stream, p).unwrap_or(false) {
                    outs.add(p, chain.clone());
                }
            }
        }
    }

    fn call(&mut self, rule: usize, prec: usize, p: usize, chain: &Chain, outs: &mut Outs) {
        for node in self.rule(rule, p, prec).iter() {
            outs.add(node.end, push(chain, Node::Rule(node.clone())));
        }
    }

    fn sequence(&mut self, items: &[E], p: usize, chain: &Chain, outs: &mut Outs) {
        let mut states = vec![(p, chain.clone())];
        for item in items {
            let mut next = Outs::default();
            for (q, partial) in &states {
                self.element(item, *q, partial, &mut next);
            }
            if next.list.is_empty() {
                return;
            }
            states = next.list;
        }
        for (end, partial) in states {
            outs.add(end, partial);
        }
    }

    /// A greedy loop: more iterations first. A position reached again is not read again, since
    /// the first path to it is the preferred one.
    fn star(
        &mut self,
        item: &E,
        p: usize,
        chain: &Chain,
        outs: &mut Outs,
        visited: &mut HashSet<usize>,
    ) {
        if !visited.insert(p) {
            return;
        }
        let mut once = Outs::default();
        self.element(item, p, chain, &mut once);
        for (q, next) in once.list {
            if q > p {
                self.star(item, q, &next, outs, visited);
            }
        }
        outs.add(p, chain.clone());
    }
}

/// The rule an alternative calls first, as `SwiftQuickPrediction.firstCall` finds it.
fn first_call(e: &E) -> Option<usize> {
    match e {
        E::Rule(rule) => Some(*rule),
        E::Seq(items) => items.first().and_then(first_call),
        _ => None,
    }
}

/// Every predicate of the grammar that this port does not evaluate.
#[cfg(test)]
pub(crate) fn unknown_predicates() -> Vec<String> {
    fn walk(e: &E, out: &mut Vec<String>, stream: &Stream) {
        match e {
            E::Pred(text) if predicate(text, stream, 0).is_none() => out.push(text.clone()),
            E::Seq(items) | E::Alt(items) => items.iter().for_each(|item| walk(item, out, stream)),
            E::Opt(item) | E::Star(item) | E::Plus(item) => walk(item, out, stream),
            _ => {}
        }
    }
    let stream = Stream::new(Vec::new(), "");
    let mut out = Vec::new();
    for rule in grammar().map_or(&[][..], |g| &g.rules[..]) {
        rule.alts.iter().chain(&rule.suffixes).for_each(|alt| walk(alt, &mut out, &stream));
    }
    out
}

#[cfg(test)]
mod tests {
    #[test]
    fn every_predicate_of_the_grammar_is_ported() {
        assert_eq!(super::unknown_predicates(), Vec::<String>::new());
    }
}
