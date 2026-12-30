//! Whether the body of a function runs to its end, as far as the compiler's flow analysis sees it:
//! a function expression whose end is never reached and that has no `return` gives `never`.

use super::Typer;
use super::narrowing::{endless, jumps, statements};
use crate::domain::types::read::sigs;
use crate::domain::types::tree::{child, parts, text};
use ward_analysis_api::domain::ir::SyntaxNode;

const STATEMENT: &str = "statement";
const CLAUSES: [&str; 2] = ["caseClause", "defaultClause"];
const LOOP: &str = "iterationStatement";

/// Whether the place after a statement or a list of them is reached.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum End {
    Reached,
    NotReached,
    /// The compiler's answer depends on something that is not read here.
    Unsure,
}

impl End {
    /// The end of a choice between two branches.
    fn either(self, other: Self) -> Self {
        match (self, other) {
            (Self::Reached, _) | (_, Self::Reached) => Self::Reached,
            (Self::NotReached, Self::NotReached) => Self::NotReached,
            _ => Self::Unsure,
        }
    }
}

impl<'t> Typer<'t> {
    /// Whether the end of the function body `body` is reached.
    pub(super) fn body_end(&self, body: &'t SyntaxNode) -> End {
        self.list_end(wrapped(body))
    }

    fn list_end(&self, list: Vec<&'t SyntaxNode>) -> End {
        let mut end = End::Reached;
        for statement in list {
            match self.statement_end(statement) {
                End::NotReached => return End::NotReached,
                End::Unsure => end = End::Unsure,
                End::Reached => {}
            }
        }
        end
    }

    fn statement_end(&self, statement: &'t SyntaxNode) -> End {
        let Some(&inner) = parts(statement).first() else { return End::Reached };
        match inner.kind.as_str() {
            "returnStatement" | "throwStatement" | "breakStatement" | "continueStatement" => End::NotReached,
            "block" => self.list_end(statements(inner)),
            "ifStatement" => self.if_end(inner),
            "expressionStatement" => self.call_end(inner),
            LOOP => loop_end(inner),
            "tryStatement" => self.try_end(inner),
            "switchStatement" => self.switch_end(inner),
            "labelledStatement" if jumps(inner) || endless(inner) => End::Unsure,
            _ => End::Reached,
        }
    }

    fn if_end(&self, statement: &'t SyntaxNode) -> End {
        let branches: Vec<&SyntaxNode> = parts(statement).into_iter().filter(|part| part.kind == STATEMENT).collect();
        match branches.as_slice() {
            [then, otherwise] => self.statement_end(then).either(self.statement_end(otherwise)),
            _ => End::Reached,
        }
    }

    /// A call ends the path only when the function it names writes that it returns `never`.
    fn call_end(&self, statement: &'t SyntaxNode) -> End {
        let Some(call) = child(statement, "expressionSequence").and_then(|sequence| parts(sequence).last().copied()) else { return End::Reached };
        // only a call of a name or of a member chain ends a path for the compiler; typing the
        // others, such as the ends of long method chains, would cost and say nothing
        let callee = parts(call).first().copied().filter(|callee| child(call, "arguments").is_some() && is_name_chain(callee));
        if callee.is_none() || self.type_of(call).name() != Some("never") {
            return End::Reached;
        }
        let declared = parts(call).first().and_then(|callee| self.declaration(callee));
        let written = declared.is_some_and(|function| {
            function.kind == "functionDeclaration" && sigs::returns(child(function, "callSignature").unwrap_or(function)).name() == Some("never")
        });
        if written { End::NotReached } else { End::Unsure }
    }

    fn try_end(&self, statement: &'t SyntaxNode) -> End {
        let block = |node: &'t SyntaxNode| child(node, "block").map(|block| self.list_end(statements(block)));
        let closing = child(statement, "finallyProduction").and_then(block);
        if closing == Some(End::NotReached) {
            return End::NotReached;
        }
        let tried = block(statement).unwrap_or(End::Reached);
        let ends = child(statement, "catchProduction").and_then(block).map_or(tried, |caught| tried.either(caught));
        if closing == Some(End::Unsure) && ends == End::Reached { End::Unsure } else { ends }
    }

    /// A `switch` is left by a `break`, by the end of its last clause, or, without `default`, by a
    /// value no clause names, which only the type of the subject can rule out.
    fn switch_end(&self, statement: &'t SyntaxNode) -> End {
        let Some(block) = child(statement, "caseBlock") else { return End::Unsure };
        let clauses: Vec<&SyntaxNode> = parts(block)
            .into_iter()
            .flat_map(|part| if part.kind == "caseClauses" { parts(part) } else { vec![part] })
            .filter(|part| CLAUSES.contains(&part.kind.as_str()))
            .collect();
        let (breaks, labelled) = breaks(statement, false);
        if labelled {
            return End::Unsure;
        }
        let last = clauses.last().map_or(End::Reached, |clause| self.list_end(statements(clause)));
        if breaks || last == End::Reached {
            return End::Reached;
        }
        if clauses.iter().any(|clause| clause.kind == "defaultClause") { last } else { End::Unsure }
    }
}

/// Whether `callee` is a name or members of a name, with no call or index on the way.
fn is_name_chain(callee: &SyntaxNode) -> bool {
    !matches!(callee.kind.as_str(), "arguments" | "expressionSequence") && callee.children.iter().all(is_name_chain)
}

/// The statements of a function body, below the nodes that wrap them.
fn wrapped(node: &SyntaxNode) -> Vec<&SyntaxNode> {
    parts(node).into_iter().flat_map(|part| if part.kind == STATEMENT { vec![part] } else { wrapped(part) }).collect()
}

fn loop_end(statement: &SyntaxNode) -> End {
    if !endless(statement) {
        return End::Reached;
    }
    match breaks(statement, false) {
        (_, true) => End::Unsure,
        (true, false) => End::Reached,
        (false, false) => End::NotReached,
    }
}

/// Whether `node` has a `break` that leaves it, and whether it has one that names a label.
/// `nested` says that `node` is inside a loop or a `switch` of its own.
fn breaks(node: &SyntaxNode, nested: bool) -> (bool, bool) {
    if node.kind == "breakStatement" {
        let labelled = parts(node).get(1).is_some_and(|part| text(part) != ";");
        return (!nested && !labelled, labelled);
    }
    if super::FUNCTION_KINDS.contains(&node.kind.as_str()) {
        return (false, false);
    }
    node.children.iter().fold((false, false), |(plain, labelled), child| {
        let inside = nested || matches!(child.kind.as_str(), LOOP | "switchStatement");
        let (one, other) = breaks(child, inside);
        (plain || one, labelled || other)
    })
}
