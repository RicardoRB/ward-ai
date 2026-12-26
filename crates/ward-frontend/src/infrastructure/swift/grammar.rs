//! Reads `SwiftParser.g4`, the grammar of 0.12.x, into rules the parser walks. The grammar file is
//! the reference: the Rust parser follows its rules, alternatives and predicates one for one.

use super::lookahead::Predicate;
use std::collections::HashMap;
use std::sync::LazyLock;

/// One element of a rule.
#[derive(Debug, Clone)]
pub(crate) enum E {
    /// A token, by the index of its display name (`'if'`, `Identifier`, `EOF`) in `Grammar::tokens`.
    Tok(u32),
    /// A call of the rule with this index.
    Rule(usize),
    Seq(Vec<E>),
    Alt(Vec<E>),
    Opt(Box<E>),
    Star(Box<E>),
    Plus(Box<E>),
    /// A semantic predicate.
    Pred(Predicate),
    /// The recursive call that ends a prefix or binary alternative of a left-recursive rule, with
    /// the precedence ANTLR's rewrite passes.
    Prec(usize, usize),
}

/// One rule: its name, the kind of its node, and its alternatives.
#[derive(Debug)]
pub(crate) struct Rule {
    pub(crate) name: String,
    /// The node kind: the name without its `__variant` suffix.
    pub(crate) kind: String,
    pub(crate) alts: Vec<E>,
    /// For a left-recursive rule, the alternatives that start with the rule itself, without that
    /// first element; `alts` then holds the other alternatives.
    pub(crate) suffixes: Vec<E>,
    /// The precedence of each suffix alternative: it applies only in a call of at most that
    /// precedence. Alternative `i` of `n` has precedence `n - i + 1`, as in ANTLR.
    pub(crate) precedence: Vec<usize>,
}

/// The rules of the grammar.
#[derive(Debug)]
pub(crate) struct Grammar {
    pub(crate) rules: Vec<Rule>,
    pub(crate) index: HashMap<String, usize>,
    /// The display name of each token the rules name, by its id.
    pub(crate) tokens: HashMap<String, u32>,
    /// Per rule, by token id, whether the token can follow the rule in some context: an end of a
    /// rule before any other token cannot lead to a parse of the file.
    pub(crate) follow: Vec<Vec<bool>>,
    /// Per rule, by token id, whether the rule can start with the token; empty for a rule that can
    /// read nothing, which any token may be at.
    pub(crate) first: Vec<Vec<bool>>,
}

impl Grammar {
    pub(crate) fn rule(&self, name: &str) -> usize {
        self.index[name]
    }
}

static GRAMMAR: LazyLock<Result<Grammar, String>> =
    LazyLock::new(|| read(include_str!("SwiftParser.g4")));

/// The grammar, read once; `None` when the embedded `SwiftParser.g4` does not read (the tests of
/// this module fail then).
pub(crate) fn grammar() -> Option<&'static Grammar> {
    GRAMMAR.as_ref().ok()
}

#[derive(Debug, Clone, PartialEq)]
enum T {
    Word(String),
    Literal(String),
    Pred(String),
    Action,
    Punct(char),
}

fn tokens(text: &str) -> Result<Vec<T>, String> {
    let chars: Vec<char> = text.chars().collect();
    let mut out = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        let next = chars.get(i + 1);
        if c.is_whitespace() {
            i += 1;
        } else if c == '/' && next == Some(&'/') {
            i = skip_line_comment(&chars, i);
        } else if c == '/' && next == Some(&'*') {
            i = skip_block_comment(&chars, i);
        } else if c == '\'' {
            let (literal, end) = read_literal(&chars, i)?;
            out.push(T::Literal(literal));
            i = end;
        } else if c == '{' {
            let (token, end) = read_action(&chars, i)?;
            out.push(token);
            i = end;
        } else if c.is_alphanumeric() || c == '_' {
            let end = word_end(&chars, i);
            out.push(T::Word(chars[i..end].iter().collect()));
            i = end;
        } else {
            out.push(T::Punct(c));
            i += 1;
        }
    }
    Ok(out)
}

fn skip_line_comment(chars: &[char], mut i: usize) -> usize {
    while i < chars.len() && chars[i] != '\n' {
        i += 1;
    }
    i
}

fn skip_block_comment(chars: &[char], start: usize) -> usize {
    let mut i = start + 2;
    while i + 1 < chars.len() && !(chars[i] == '*' && chars[i + 1] == '/') {
        i += 1;
    }
    i + 2
}

fn word_end(chars: &[char], mut i: usize) -> usize {
    while i < chars.len() && (chars[i].is_alphanumeric() || chars[i] == '_') {
        i += 1;
    }
    i
}

/// The literal that opens with the quote at `start`, and the index after its closing quote.
fn read_literal(chars: &[char], start: usize) -> Result<(String, usize), String> {
    let mut literal = String::new();
    let mut i = start + 1;
    while i < chars.len() && chars[i] != '\'' {
        if chars[i] == '\\' {
            i += 1;
            literal.push(match chars.get(i) {
                Some('n') => '\n',
                Some('t') => '\t',
                Some('r') => '\r',
                Some(&other) => other,
                None => return Err("unterminated literal".into()),
            });
        } else {
            literal.push(chars[i]);
        }
        i += 1;
    }
    Ok((literal, i + 1))
}

/// The action or predicate that opens with the brace at `start`, and the index after it.
fn read_action(chars: &[char], start: usize) -> Result<(T, usize), String> {
    let mut depth = 0;
    let mut i = start;
    loop {
        match chars.get(i) {
            Some('{') => depth += 1,
            Some('}') => depth -= 1,
            Some('"') => {
                i += 1;
                while chars.get(i).is_some_and(|&c| c != '"') {
                    i += 1;
                }
            }
            None => return Err("unterminated action".into()),
            _ => {}
        }
        i += 1;
        if depth == 0 {
            break;
        }
    }
    let body: String = chars[start + 1..i - 1].iter().collect();
    if chars.get(i) == Some(&'?') {
        Ok((T::Pred(body.trim().to_owned()), i + 1))
    } else {
        Ok((T::Action, i))
    }
}

/// A rule body before rule names are resolved.
#[derive(Debug, Clone)]
enum R {
    Tok(String),
    Call(String),
    Seq(Vec<R>),
    Alt(Vec<R>),
    Opt(Box<R>),
    Star(Box<R>),
    Plus(Box<R>),
    Pred(String),
}

struct Reader {
    tokens: Vec<T>,
    at: usize,
}

impl Reader {
    fn peek(&self) -> Option<&T> {
        self.tokens.get(self.at)
    }

    fn punct(&self, c: char) -> bool {
        self.peek() == Some(&T::Punct(c))
    }

    fn expect(&mut self, c: char) -> Result<(), String> {
        if self.punct(c) {
            self.at += 1;
            Ok(())
        } else {
            Err(format!("expected {c} at token {} ({:?})", self.at, self.peek()))
        }
    }

    fn alternatives(&mut self) -> Result<Vec<R>, String> {
        let mut alts = vec![self.sequence()?];
        while self.punct('|') {
            self.at += 1;
            alts.push(self.sequence()?);
        }
        Ok(alts)
    }

    fn sequence(&mut self) -> Result<R, String> {
        let mut items = Vec::new();
        loop {
            match self.peek() {
                None | Some(T::Punct('|' | ')' | ';')) => break,
                Some(T::Punct('#')) => {
                    // an alternative label names a context class only
                    self.at += 2;
                }
                _ => {
                    if let Some(item) = self.element()? {
                        items.push(item);
                    }
                }
            }
        }
        Ok(if items.len() == 1 { items.remove(0) } else { R::Seq(items) })
    }

    fn element(&mut self) -> Result<Option<R>, String> {
        let atom = match self.tokens.get(self.at).cloned() {
            Some(T::Literal(text)) => R::Tok(format!("'{text}'")),
            Some(T::Word(word)) => {
                if word.starts_with(|c: char| c.is_uppercase()) {
                    R::Tok(word)
                } else {
                    R::Call(word)
                }
            }
            Some(T::Pred(text)) => {
                self.at += 1;
                return Ok(Some(R::Pred(text)));
            }
            Some(T::Action) => {
                self.at += 1;
                return Ok(None);
            }
            Some(T::Punct('(')) => {
                self.at += 1;
                let alts = self.alternatives()?;
                if !self.punct(')') {
                    return Err(format!("expected ) at token {}", self.at));
                }
                if alts.len() == 1 { alts.into_iter().next().unwrap_or(R::Seq(Vec::new())) } else { R::Alt(alts) }
            }
            other => return Err(format!("unexpected {other:?} at token {}", self.at)),
        };
        self.at += 1;
        let item = match self.peek() {
            Some(T::Punct('?')) => R::Opt(Box::new(atom)),
            Some(T::Punct('*')) => R::Star(Box::new(atom)),
            Some(T::Punct('+')) => R::Plus(Box::new(atom)),
            _ => return Ok(Some(atom)),
        };
        self.at += 1;
        if self.punct('?') {
            return Err("non-greedy loops are not supported".into());
        }
        Ok(Some(item))
    }
}

fn read(text: &str) -> Result<Grammar, String> {
    let mut reader = Reader { tokens: tokens(text)?, at: 0 };
    let mut raw: Vec<(String, Vec<R>)> = Vec::new();
    while let Some(token) = reader.peek().cloned() {
        match token {
            T::Word(word) if word == "parser" => {
                while !reader.punct(';') {
                    reader.at += 1;
                }
                reader.at += 1;
            }
            T::Word(word) if word == "options" => {
                reader.at += 1;
                // `options { ... }` reads as one action token
                reader.at += 1;
            }
            T::Word(name) => {
                reader.at += 1;
                reader.expect(':')?;
                let alts = reader.alternatives()?;
                reader.expect(';')?;
                raw.push((name, alts));
            }
            other => return Err(format!("unexpected {other:?} at token {}", reader.at)),
        }
    }
    let index: HashMap<String, usize> =
        raw.iter().enumerate().map(|(i, (name, _))| (name.clone(), i)).collect();
    let mut names: HashMap<String, u32> = HashMap::new();
    let mut rules = Vec::new();
    for (name, alts) in &raw {
        let mut primaries = Vec::new();
        let mut suffixes = Vec::new();
        let mut precedence = Vec::new();
        let recursive = alts.iter().any(|alt| starts_with(alt, name));
        for (number, alt) in alts.iter().enumerate() {
            let prec = alts.len() - number;
            if starts_with(alt, name) {
                let R::Seq(items) = alt else { continue };
                let mut rest = resolve(&R::Seq(items[1..].to_vec()), &index, &mut names)?;
                // a binary alternative reads its right operand one level tighter
                end_call(&mut rest, index[name], prec + 1);
                suffixes.push(rest);
                precedence.push(prec);
            } else {
                let mut primary = resolve(alt, &index, &mut names)?;
                if recursive {
                    // a prefix alternative reads its operand at its own level
                    end_call(&mut primary, index[name], prec);
                }
                primaries.push(primary);
            }
        }
        let kind = name.rfind("__").map_or(name.as_str(), |at| &name[..at]).to_owned();
        rules.push(Rule { name: name.clone(), kind, alts: primaries, suffixes, precedence });
    }
    let first = first_sets(&rules, names.len());
    let follow = follow_sets(&first);
    let first = first.first.into_iter().zip(first.nullable);
    let first = first.map(|(set, nullable)| if nullable { Vec::new() } else { set }).collect();
    Ok(Grammar { rules, index, tokens: names, follow, first })
}

fn starts_with(alt: &R, name: &str) -> bool {
    matches!(alt, R::Seq(items) if matches!(items.first(), Some(R::Call(first)) if first == name))
}

/// Turns a call of `rule` that ends a sequence of two or more items into a call with `prec`.
fn end_call(alt: &mut E, rule: usize, prec: usize) {
    if let E::Seq(items) = alt
        && items.len() > 1
        && let Some(last) = items.last_mut()
        && matches!(last, E::Rule(called) if *called == rule)
    {
        *last = E::Prec(rule, prec);
    }
}

fn resolve(
    body: &R,
    index: &HashMap<String, usize>,
    names: &mut HashMap<String, u32>,
) -> Result<E, String> {
    let mut all = |items: &[R]| {
        items.iter().map(|item| resolve(item, index, names)).collect::<Result<Vec<_>, _>>()
    };
    Ok(match body {
        R::Tok(name) => {
            let next = u32::try_from(names.len()).map_err(|_| "too many tokens")?;
            E::Tok(*names.entry(name.clone()).or_insert(next))
        }
        R::Call(name) => E::Rule(*index.get(name).ok_or_else(|| format!("unknown rule {name}"))?),
        R::Seq(items) => E::Seq(all(items)?),
        R::Alt(items) => E::Alt(all(items)?),
        R::Opt(item) => E::Opt(Box::new(resolve(item, index, names)?)),
        R::Star(item) => E::Star(Box::new(resolve(item, index, names)?)),
        R::Plus(item) => E::Plus(Box::new(resolve(item, index, names)?)),
        R::Pred(text) => {
            E::Pred(Predicate::read(text).ok_or_else(|| format!("unknown predicate {text}"))?)
        }
    })
}

type Set = Vec<bool>;

fn union(into: &mut Set, from: &Set) -> bool {
    let mut changed = false;
    for (slot, &value) in into.iter_mut().zip(from) {
        if value && !*slot {
            *slot = true;
            changed = true;
        }
    }
    changed
}

/// What one element can start with and whether it can read nothing; predicates read nothing.
struct First<'g> {
    rules: &'g [Rule],
    nullable: Vec<bool>,
    first: Vec<Set>,
    size: usize,
}

impl First<'_> {
    fn of(&self, e: &E) -> (Set, bool) {
        match e {
            E::Tok(id) => {
                let mut set = vec![false; self.size];
                set[*id as usize] = true;
                (set, false)
            }
            E::Rule(rule) | E::Prec(rule, _) => (self.first[*rule].clone(), self.nullable[*rule]),
            E::Seq(items) => {
                let mut set = vec![false; self.size];
                for item in items {
                    let (first, nullable) = self.of(item);
                    union(&mut set, &first);
                    if !nullable {
                        return (set, false);
                    }
                }
                (set, true)
            }
            E::Alt(items) => {
                let mut set = vec![false; self.size];
                let mut any = false;
                for item in items {
                    let (first, nullable) = self.of(item);
                    union(&mut set, &first);
                    any |= nullable;
                }
                (set, any)
            }
            E::Opt(item) | E::Star(item) => (self.of(item).0, true),
            E::Plus(item) => self.of(item),
            E::Pred(_) => (vec![false; self.size], true),
        }
    }

    fn compute(&mut self) {
        let mut changed = true;
        while changed {
            changed = false;
            for (index, rule) in self.rules.iter().enumerate() {
                let (mut set, nullable) = self.of(&E::Alt(rule.alts.clone()));
                if nullable {
                    union(&mut set, &self.of(&E::Alt(rule.suffixes.clone())).0);
                }
                changed |= union(&mut self.first[index], &set);
                if nullable && !self.nullable[index] {
                    self.nullable[index] = true;
                    changed = true;
                }
            }
        }
    }

    /// Adds to `follow` what follows each rule call in `e`, given what follows `e`.
    fn walk(&self, e: &E, after: &Set, follow: &mut [Set], changed: &mut bool) {
        match e {
            E::Rule(rule) | E::Prec(rule, _) => *changed |= union(&mut follow[*rule], after),
            E::Seq(items) => {
                let mut next = after.clone();
                for item in items.iter().rev() {
                    self.walk(item, &next, follow, changed);
                    let (first, nullable) = self.of(item);
                    if !nullable {
                        next = vec![false; self.size];
                    }
                    union(&mut next, &first);
                }
            }
            E::Alt(items) => items.iter().for_each(|item| self.walk(item, after, follow, changed)),
            E::Opt(item) => self.walk(item, after, follow, changed),
            E::Star(item) | E::Plus(item) => {
                let mut next = after.clone();
                union(&mut next, &self.of(item).0);
                self.walk(item, &next, follow, changed);
            }
            E::Tok(_) | E::Pred(_) => {}
        }
    }
}

fn first_sets(rules: &[Rule], size: usize) -> First<'_> {
    let mut first = First {
        rules,
        nullable: vec![false; rules.len()],
        first: vec![vec![false; size]; rules.len()],
        size,
    };
    first.compute();
    first
}

fn follow_sets(first: &First<'_>) -> Vec<Set> {
    let (rules, size) = (first.rules, first.size);
    let mut follow = vec![vec![false; size]; rules.len()];
    let mut changed = true;
    while changed {
        changed = false;
        for (index, rule) in rules.iter().enumerate() {
            // a left-recursive rule is followed by its suffixes, inside its own next node
            let mut after = follow[index].clone();
            union(&mut after, &first.of(&E::Alt(rule.suffixes.clone())).0);
            changed |= union(&mut follow[index], &after);
            for alt in rule.alts.iter().chain(&rule.suffixes) {
                first.walk(alt, &after, &mut follow, &mut changed);
            }
        }
    }
    follow
}

#[cfg(test)]
mod tests {
    use super::{grammar, read};

    #[test]
    fn reads_every_rule_of_the_grammar() {
        let grammar = grammar().expect("SwiftParser.g4 reads");
        assert!(grammar.rules.len() > 300, "{}", grammar.rules.len());
        let postfix = &grammar.rules[grammar.rule("postfix_expression")];
        assert_eq!(postfix.alts.len(), 2);
        assert!(postfix.suffixes.len() > 10);
        assert_eq!(grammar.rules[grammar.rule("expression__condition")].kind, "expression");
        assert!(read(include_str!("SwiftParser.g4")).is_ok());
    }

    #[test]
    fn a_predicate_that_is_not_ported_stops_the_grammar() {
        let error = read("a : {Unknown.test(_input)}? 'x' ;").expect_err("an unknown predicate");
        assert!(error.contains("Unknown.test"), "{error}");
    }

    #[test]
    fn a_rule_that_can_read_nothing_may_be_at_any_token() {
        let grammar = read("a : 'x' b ; b : 'y'? ; c : b 'z' ;").expect("a grammar");
        let starts = |rule: &str, token: &str| grammar.first[grammar.rule(rule)][grammar.tokens[token] as usize];
        assert!(starts("a", "'x'") && !starts("a", "'y'"));
        assert!(starts("c", "'y'") && starts("c", "'z'") && !starts("c", "'x'"));
        assert!(grammar.first[grammar.rule("b")].is_empty());
    }
}
