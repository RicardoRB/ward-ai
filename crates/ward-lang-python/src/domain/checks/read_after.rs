//! Whether a variable of a loop can be read after the loop before something binds it again. A
//! comprehension keeps its variables to itself, so such a read would no longer find a value.
use super::helpers::{binding_targets, defined_name, is_token, unwrap_any};
use super::loop_index::{FileIndex, Key, Uses};
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use ward_analysis_api::domain::ir::SyntaxNode;

/// What running a statement does to the value the loop left in the variable.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Flow {
    Read,
    /// Bound again, or the path ends: what follows cannot see the value.
    Ends,
    Continues,
}

/// A block run from each of its statements: where each starts and what running from it does.
pub(super) struct Run {
    starts: Vec<usize>,
    flows: Vec<Flow>,
}

impl Run {
    /// What running the statements that start after `offset` does.
    fn after(&self, offset: usize) -> Flow {
        let at = self.starts.partition_point(|&start| start <= offset);
        self.flows.get(at).copied().unwrap_or(Flow::Continues)
    }
}

/// The blocks run so far, by block and variable, so that each is run once however many loops ask.
pub(super) type Runs = RefCell<HashMap<(usize, Key), Rc<Run>>>;

/// One loop variable.
struct Variable<'i, 's> {
    key: Key,
    uses: &'i Uses,
    index: &'i FileIndex<'s>,
}

/// Whether one of `variables` can be read once `loop_node` is done. `ancestors` are root first.
pub(super) fn read_after(index: &FileIndex<'_>, ancestors: &[&SyntaxNode], loop_node: &SyntaxNode, variables: &[String]) -> bool {
    let scope = index.scope_around(ancestors);
    let start = ancestors.iter().rposition(|a| matches!(a.kind.as_str(), "funcdef" | "classdef")).unwrap_or(0);
    variables.iter().any(|name| {
        let key = (scope, name.clone());
        index.names.declares_outward(&key) || index.uses(&key).is_some_and(|uses| {
            let variable = Variable { key, uses, index };
            // A read inside the loop sees what that pass bound, so without another one no walk is needed.
            uses.deferred_outside(loop_node) || (uses.read_outside(loop_node) && follows(&variable, &ancestors[start..], loop_node))
        })
    })
}

/// Walks from the loop out to its scope, over everything that can run after it.
fn follows(variable: &Variable<'_, '_>, chain: &[&SyntaxNode], loop_node: &SyntaxNode) -> bool {
    let mut inner = loop_node;
    let mut ended = false;
    for &parent in chain.iter().rev() {
        let flow = match parent.kind.as_str() {
            "block" | "file_input" if !ended => variable.block(parent).after(inner.span.start_offset()),
            "for_stmt" | "while_stmt" if !ended => next_pass(variable, parent, inner),
            // handlers and `finally` also run when an exception leaves the loop half way
            "try_stmt" => clauses_after(variable, parent, inner),
            _ => Flow::Continues,
        };
        match flow {
            Flow::Read => return true,
            Flow::Ends => ended = true,
            Flow::Continues => {}
        }
        inner = parent;
    }
    false
}

/// The `else` of the outer loop and, on its next pass, its body from the start.
fn next_pass(variable: &Variable<'_, '_>, outer: &SyntaxNode, inner: &SyntaxNode) -> Flow {
    let after = outer.children.iter().skip_while(|child| !std::ptr::eq(*child, inner)).skip(1);
    if after.map(|child| variable.part(child)).any(|flow| flow == Flow::Read) {
        return Flow::Read;
    }
    let body = outer.children.iter().find(|child| is_body(child));
    let rebound = outer.kind == "for_stmt" && outer.children.get(1).is_some_and(|target| variable.uses.writes.any_in(target));
    let header = outer.kind == "while_stmt" && outer.children.get(1).is_some_and(|test| variable.uses.reads.any_in(test));
    let read = !rebound && (header || body.is_some_and(|body| std::ptr::eq(body, inner) && variable.part(body) == Flow::Read));
    if read { Flow::Read } else { Flow::Continues }
}

fn clauses_after(variable: &Variable<'_, '_>, statement: &SyntaxNode, inner: &SyntaxNode) -> Flow {
    let after = statement.children.iter().skip_while(|child| !std::ptr::eq(*child, inner)).skip(1);
    let read = after.map(|child| variable.part(child)).any(|flow| flow == Flow::Read);
    if read { Flow::Read } else { Flow::Continues }
}

impl Variable<'_, '_> {
    /// The statements of a block, each run on until one reads the value or ends the search.
    fn block(&self, body: &SyntaxNode) -> Rc<Run> {
        let id = (std::ptr::from_ref(body) as usize, self.key.clone());
        if let Some(run) = self.index.runs.borrow().get(&id) {
            return Rc::clone(run);
        }
        let statements = body_statements(body);
        let mut flows = vec![Flow::Continues; statements.len()];
        let mut later = Flow::Continues;
        for (flow, statement) in flows.iter_mut().zip(&statements).rev() {
            let own = self.statement(statement);
            later = if own == Flow::Continues { later } else { own };
            *flow = later;
        }
        let run = Rc::new(Run { starts: statements.iter().map(|statement| statement.span.start_offset()).collect(), flows });
        self.index.runs.borrow_mut().insert(id, Rc::clone(&run));
        run
    }

    /// Runs the whole of a block.
    fn run(&self, body: &SyntaxNode) -> Flow {
        self.block(body).flows.first().copied().unwrap_or(Flow::Continues)
    }

    fn statement(&self, statement: &SyntaxNode) -> Flow {
        let node = unwrap_any(statement);
        match node.kind.as_str() {
            "simple_stmts" => self.run(node),
            "if_stmt" => self.branches(node),
            "for_stmt" => self.for_loop(node),
            "while_stmt" | "match_stmt" => self.optional(node),
            "try_stmt" => self.try_statement(node),
            "with_stmt" => self.with_statement(node),
            "async_stmt" => node.children.last().map_or(Flow::Continues, |inner| self.statement(inner)),
            _ => self.simple(node),
        }
    }

    fn simple(&self, node: &SyntaxNode) -> Flow {
        if self.uses.reads.any_in(node) {
            return Flow::Read;
        }
        let ends = match node.kind.as_str() {
            "return_stmt" | "raise_stmt" => true,
            "expr_stmt" => binding_targets(node).into_iter().any(|target| self.uses.writes.any_in(target)),
            "funcdef" | "classdef" => defined_name(node).as_deref() == Some(self.key.1.as_str()),
            _ => false,
        };
        if ends { Flow::Ends } else { Flow::Continues }
    }

    /// An `if` ends the search only when it has an `else` and every branch does.
    fn branches(&self, node: &SyntaxNode) -> Flow {
        let flows: Vec<Flow> = node.children.iter().map(|child| self.part(child)).collect();
        if flows.contains(&Flow::Read) {
            return Flow::Read;
        }
        let exhaustive = node.children.iter().any(|child| is_token(child, "else"));
        let all_end = node.children.iter().zip(&flows).filter(|(child, _)| is_body(child)).all(|(_, flow)| *flow == Flow::Ends);
        if exhaustive && all_end { Flow::Ends } else { Flow::Continues }
    }

    /// A part of a compound statement: a body runs in order, a condition or header only reads.
    fn part(&self, child: &SyntaxNode) -> Flow {
        if is_body(child) {
            self.run(child)
        } else if self.uses.reads.any_in(child) {
            Flow::Read
        } else {
            Flow::Continues
        }
    }

    /// Parts that may or may not run: they can read the value, never end the search.
    fn optional(&self, node: &SyntaxNode) -> Flow {
        let read = node.children.iter().any(|child| self.part(child) == Flow::Read);
        if read { Flow::Read } else { Flow::Continues }
    }

    /// A loop that binds the name again reads the new value in its body; its `else` and whatever
    /// follows can still see the old one, when there was nothing to loop over.
    fn for_loop(&self, node: &SyntaxNode) -> Flow {
        let rebinds = node.children.get(1).is_some_and(|target| self.uses.writes.any_in(target));
        let first_body = node.children.iter().position(is_body);
        let read = node.children.iter().enumerate().any(|(at, child)| {
            !(rebinds && (at == 1 || Some(at) == first_body)) && self.part(child) == Flow::Read
        });
        if read { Flow::Read } else { Flow::Continues }
    }

    fn with_statement(&self, node: &SyntaxNode) -> Flow {
        for child in &node.children {
            if child.kind == "with_item" {
                if self.uses.reads.any_in(child) {
                    return Flow::Read;
                }
                if child.children.get(2).is_some_and(|target| self.uses.writes.any_in(target)) {
                    return Flow::Ends;
                }
            } else {
                let flow = self.part(child);
                if flow != Flow::Continues {
                    return flow;
                }
            }
        }
        Flow::Continues
    }

    /// Only `finally` is sure to run, so only its binding ends the search.
    fn try_statement(&self, node: &SyntaxNode) -> Flow {
        if self.optional(node) == Flow::Read {
            return Flow::Read;
        }
        let finally = node.children.iter().position(|child| is_token(child, "finally"));
        let last = finally.and_then(|_| node.children.last());
        last.map_or(Flow::Continues, |body| self.part(body))
    }
}

/// Whether a part of a compound statement is a body: a block, or statements on the header's line.
fn is_body(node: &SyntaxNode) -> bool {
    matches!(node.kind.as_str(), "block" | "simple_stmts")
}

fn body_statements(body: &SyntaxNode) -> Vec<&SyntaxNode> {
    if body.kind == "simple_stmts" {
        return body.children.iter().filter(|child| child.kind == "simple_stmt").collect();
    }
    super::shapes::statements(body)
}
