//! The parser core: the token cursor, the combinators every rule uses, and the file level of
//! `KotlinParser.g4`.
//!
//! Each rule follows its grammar rule term by term. Where ANTLR's adaptive prediction looks ahead,
//! a rule tries an alternative and rewinds when it fails, taking the first (greedy) alternative that
//! still parses, as ANTLR does when more than one is viable.

use super::token::T;
use ward_frontend_core::infrastructure::rule_node::J;
use ward_frontend_core::infrastructure::source::Tok;
use std::collections::HashMap;

/// The children a rule collects.
pub(super) type C = Vec<J>;

/// A memoized rule, its position and the flags that change what it reads.
type MemoKey = (&'static str, usize, Option<usize>, bool, Option<usize>);

/// A memoized result: the node and the position after it, and the furthest failure inside.
type Memo = (Option<(J, usize)>, usize);

/// What a term returns: `None` when it does not match.
pub(super) type M = Option<()>;

pub(super) struct P {
    ts: Vec<T>,
    toks: Vec<Tok>,
    pub(super) pos: usize,
    /// The most `simpleUserType` segments the next `userType` may read.
    pub(super) limit: Option<usize>,
    /// When set, a `typeArguments` leaves a `?` after it to the `nullableType` around it.
    pub(super) bare_args: bool,
    /// The first token of the delegate expression after `by` in a supertype list, while it is read.
    pub(super) delegation_start: Option<usize>,
    /// The results of rules already tried at a position with the same flags.
    memo: HashMap<MemoKey, Memo>,
    /// The furthest token a term failed on: where a syntax error is reported.
    pub(super) furthest: usize,
    /// The most nodes the file may have, and the nodes of the top-level declarations read so far
    /// (#1250). They are in the tree if the file parses, so once they pass the limit the file is
    /// over it and the parse stops.
    max_nodes: u64,
    read_nodes: u64,
    /// A parse that only counts reads each top-level declaration, counts it and drops it, so its
    /// memory does not grow with the file (#1294).
    counting: bool,
}

// Reading tokens.
impl P {
    pub(super) fn new(ts: Vec<T>, toks: Vec<Tok>, max_nodes: u64, counting: bool) -> Self {
        P {
            max_nodes,
            counting,
            read_nodes: 0,
            ts,
            toks,
            pos: 0,
            limit: None,
            bare_args: false,
            furthest: 0,
            delegation_start: None,
            memo: HashMap::new(),
        }
    }

    /// Whether a `{` here is outside every bracket of the delegate expression being read, where it
    /// opens the class body and never a trailing lambda.
    pub(super) fn opens_class_body(&self) -> bool {
        self.delegation_start.is_some_and(|start| {
            let depth = self.ts[start..self.pos].iter().fold(0_usize, |depth, token| match token {
                T::Lparen | T::Lsquare | T::Lcurl | T::LineStrExprStart | T::MultiLineStrExprStart => depth + 1,
                T::Rparen | T::Rsquare | T::Rcurl => depth.saturating_sub(1),
                _ => depth,
            });
            depth == 0
        })
    }

    /// The type of the token `k` places ahead.
    pub(super) fn la(&self, k: usize) -> T {
        self.ts.get(self.pos + k).copied().unwrap_or(T::Eof)
    }

    pub(super) fn at(&self, t: T) -> bool {
        self.la(0) == t
    }

    fn token(&mut self) -> J {
        let index = self.pos.min(self.toks.len() - 1);
        self.pos += 1;
        J::T(self.toks[index].clone())
    }

    /// Takes the next token when it has type `t`.
    pub(super) fn eat(&mut self, c: &mut C, t: T) -> bool {
        if self.at(t) {
            let token = self.token();
            c.push(token);
            true
        } else {
            self.furthest = self.furthest.max(self.pos);
            false
        }
    }

    /// Takes the next token when it has type `t`, else fails.
    pub(super) fn need(&mut self, c: &mut C, t: T) -> M {
        self.eat(c, t).then_some(())
    }

    /// Takes the next token when its type is one of `ts`.
    pub(super) fn one_of(&mut self, c: &mut C, ts: &[T]) -> M {
        if ts.contains(&self.la(0)) {
            let token = self.token();
            c.push(token);
            Some(())
        } else {
            self.furthest = self.furthest.max(self.pos);
            None
        }
    }

    /// `NL*`.
    pub(super) fn nls(&mut self, c: &mut C) {
        while self.eat(c, T::Nl) {}
    }
}

// Combinators and memoization.
impl P {
    /// A rule node: its children, or an empty rule on the next token when it matched nothing.
    pub(super) fn rule(
        &mut self,
        kind: &'static str,
        f: impl FnOnce(&mut Self, &mut C) -> M,
    ) -> Option<J> {
        let save = self.pos;
        let mut c = Vec::new();
        if f(self, &mut c).is_some() {
            if c.is_empty() {
                // ANTLR's stop token of an empty rule is the token before its start: no width.
                let index = self.pos.min(self.toks.len() - 1);
                let mut start = self.toks[index].clone();
                start.stop = start.start - 1;
                return Some(J::E(kind, start));
            }
            Some(J::R(kind, c))
        } else {
            self.pos = save;
            None
        }
    }

    /// Adds a sub-rule to `c`, or fails.
    pub(super) fn sub(&mut self, c: &mut C, node: Option<J>) -> M {
        c.push(node?);
        Some(())
    }

    /// Runs the rule `f` once per position and flags; types re-read on every alternative of the
    /// rules around them would otherwise take exponential time.
    pub(super) fn memo(
        &mut self,
        name: &'static str,
        f: impl FnOnce(&mut Self) -> Option<J>,
    ) -> Option<J> {
        let key = (
            name,
            self.pos,
            self.limit,
            self.bare_args,
            self.delegation_start,
        );
        // A memoized rule reads the segment limit, so the limit is spent either way.
        self.limit = None;
        if let Some((result, furthest)) = self.memo.get(&key) {
            self.furthest = self.furthest.max(*furthest);
            return result.as_ref().map(|(node, end)| {
                self.pos = *end;
                node.clone()
            });
        }
        self.limit = key.2;
        let node = f(self);
        self.limit = None;
        let result = node.clone().map(|n| (n, self.pos));
        self.memo.insert(key, (result, self.furthest));
        node
    }

    /// Adds the rule `f` reads, or fails.
    pub(super) fn then(&mut self, c: &mut C, f: fn(&mut Self) -> Option<J>) -> M {
        let node = f(self);
        self.sub(c, node)
    }

    /// `(NL* f)?`.
    pub(super) fn nl_opt(&mut self, c: &mut C, f: fn(&mut Self) -> Option<J>) -> bool {
        self.opt(c, |p, c| {
            p.nls(c);
            p.then(c, f)
        })
    }

    /// `(...)?`: runs `f`, and rewinds when it fails.
    pub(super) fn opt(&mut self, c: &mut C, f: impl FnOnce(&mut Self, &mut C) -> M) -> bool {
        let save = (self.pos, c.len());
        if f(self, c).is_some() {
            true
        } else {
            self.pos = save.0;
            c.truncate(save.1);
            false
        }
    }

    /// `(...)*`: runs `f` while it matches and moves on.
    pub(super) fn star(&mut self, c: &mut C, mut f: impl FnMut(&mut Self, &mut C) -> M) {
        loop {
            let before = self.pos;
            if !self.opt(c, &mut f) || self.pos == before {
                return;
            }
        }
    }

    /// `(...)+`.
    pub(super) fn plus(&mut self, c: &mut C, mut f: impl FnMut(&mut Self, &mut C) -> M) -> M {
        f(self, c)?;
        self.star(c, f);
        Some(())
    }

    /// The first of `alternatives` that matches.
    pub(super) fn first(&mut self, alternatives: &[fn(&mut Self) -> Option<J>]) -> Option<J> {
        alternatives
            .iter()
            .find_map(|alternative| alternative(self))
    }
}

// Reading nodes and reporting errors.
impl P {
    /// The 1-based line and column of the furthest token a term failed on.
    pub(super) fn error_position(&self) -> (usize, usize) {
        let token = &self.toks[self.furthest.min(self.toks.len() - 1)];
        (token.line, token.col + 1)
    }

    /// The nodes of the top-level declarations read so far.
    pub(super) const fn read_nodes(&self) -> u64 {
        self.read_nodes
    }

    /// Whether the top-level declarations read so far have more nodes than the limit.
    pub(super) fn over(&self) -> bool {
        self.read_nodes > self.max_nodes
    }

    /// Counts the nodes of a top-level declaration just read.
    fn read(&mut self, node: Option<&J>) {
        let (mut count, mut pending) = (0_u64, node.into_iter().collect::<Vec<_>>());
        while let Some(next) = pending.pop() {
            count += 1;
            if let J::R(_, children) = next {
                pending.extend(children);
            }
        }
        self.read_nodes = self.read_nodes.saturating_add(count);
    }

    /// `topLevelObject`, stopping the parse once the declarations read are over the limit.
    fn top_level_read(&mut self, c: &mut C) -> M {
        if self.over() {
            return None;
        }
        let next = self.top_level_object();
        self.read(next.as_ref());
        if self.counting {
            // The memo holds the nodes of the declaration; the parse never goes back before it.
            self.memo.clear();
            return next.map(|_| ());
        }
        self.sub(c, next)
    }
}

// Files and their headers.
impl P {
    /// `kotlinFile`.
    pub(super) fn kotlin_file(&mut self) -> Option<J> {
        self.rule("kotlinFile", |p, c| {
            p.nls(c);
            let preamble = p.preamble();
            p.sub(c, preamble)?;
            p.star(c, |p, c| p.anysemi(c));
            p.opt(c, |p, c| {
                p.top_level_read(c)?;
                p.star(c, |p, c| {
                    p.plus(c, |p, c| p.anysemi(c))?;
                    p.opt(c, |p, c| p.top_level_read(c));
                    Some(())
                });
                Some(())
            });
            p.need(c, T::Eof)
        })
    }

    /// `script`: a preamble, then expressions separated by newlines or semicolons.
    pub(super) fn script(&mut self) -> Option<J> {
        self.rule("script", |p, c| {
            p.nls(c);
            let preamble = p.preamble();
            p.sub(c, preamble)?;
            p.star(c, |p, c| p.anysemi(c));
            p.opt(c, |p, c| {
                p.then(c, Self::expression)?;
                p.star(c, |p, c| {
                    p.plus(c, |p, c| p.anysemi(c))?;
                    p.opt(c, |p, c| p.then(c, Self::expression));
                    Some(())
                });
                Some(())
            });
            p.need(c, T::Eof)
        })
    }

    fn preamble(&mut self) -> Option<J> {
        self.rule("preamble", |p, c| {
            if let Some(annotations) = p.file_annotations() {
                c.push(annotations);
            }
            let header = p.package_header();
            p.sub(c, header)?;
            let imports = p.rule("importList", |p, c| {
                p.star(c, |p, c| {
                    let header = p.import_header();
                    p.sub(c, header)
                });
                Some(())
            });
            p.sub(c, imports)
        })
    }

    fn file_annotations(&mut self) -> Option<J> {
        self.rule("fileAnnotations", |p, c| {
            p.plus(c, |p, c| {
                let annotation = p.file_annotation();
                p.sub(c, annotation)
            })
        })
    }

    fn file_annotation(&mut self) -> Option<J> {
        self.rule("fileAnnotation", |p, c| {
            p.plus(c, |p, c| {
                p.need(c, T::FileSite)?;
                p.need(c, T::Colon)?;
                if p.eat(c, T::Lsquare) {
                    p.plus(c, |p, c| {
                        let annotation = p.unescaped_annotation();
                        p.sub(c, annotation)
                    })?;
                    p.need(c, T::Rsquare)?;
                } else {
                    let annotation = p.unescaped_annotation();
                    p.sub(c, annotation)?;
                }
                p.opt(c, |p, c| {
                    let semi = p.semi();
                    p.sub(c, semi)
                });
                Some(())
            })
        })
    }

    fn package_header(&mut self) -> Option<J> {
        self.rule("packageHeader", |p, c| {
            p.opt(c, |p, c| {
                p.with_modifiers(c, "modifierList", |p, c| {
                    p.need(c, T::Package)?;
                    let name = p.identifier();
                    p.sub(c, name)?;
                    p.opt(c, |p, c| {
                        let semi = p.semi();
                        p.sub(c, semi)
                    });
                    Some(())
                })
            });
            Some(())
        })
    }

    fn import_header(&mut self) -> Option<J> {
        self.rule("importHeader", |p, c| {
            p.need(c, T::Import)?;
            let name = p.identifier();
            p.sub(c, name)?;
            if p.at(T::Dot) && p.la(1) == T::Mult {
                p.eat(c, T::Dot);
                p.eat(c, T::Mult);
            } else if p.at(T::As) {
                let alias = p.rule("importAlias", |p, c| {
                    p.need(c, T::As)?;
                    let name = p.simple_identifier();
                    p.sub(c, name)
                });
                p.sub(c, alias)?;
            }
            p.opt(c, |p, c| {
                let semi = p.semi();
                p.sub(c, semi)
            });
            Some(())
        })
    }

    fn top_level_object(&mut self) -> Option<J> {
        self.rule("topLevelObject", |p, c| {
            let declaration = p.first(&[
                Self::class_declaration,
                Self::object_declaration,
                Self::function_declaration,
                Self::property_declaration,
                Self::type_alias,
            ]);
            p.sub(c, declaration)
        })
    }

    /// `semi`: `NL+`, or `NL* SEMICOLON NL*`.
    pub(super) fn semi(&mut self) -> Option<J> {
        self.rule("semi", |p, c| {
            if p.at(T::Nl) {
                p.nls(c);
                return Some(());
            }
            p.need(c, T::Semicolon)?;
            p.nls(c);
            Some(())
        })
    }

    /// `anysemi`.
    pub(super) fn anysemi(&mut self, c: &mut C) -> M {
        let node = self.rule("anysemi", |p, c| p.one_of(c, &[T::Nl, T::Semicolon]));
        self.sub(c, node)
    }
}
