//! Tells from the syntax of a file whether an operand may be `null`: a safe call, an index, an
//! `as?` cast, or a name whose every declaration in the file is written or initialized nullable.

use super::{child, operand};
use std::collections::HashMap;
use ward_analysis_api::domain::ir::{Span, SyntaxNode};
use ward_analysis_engine::domain::check::{text, visits};

const POSTFIX: &str = "postfixUnaryExpression";
/// How far a name is followed through the initializers of other names.
const MAX_STEPS: usize = 4;

/// What one declaration of a name says.
enum Declared<'a> {
    Written(bool),
    Initialized(&'a SyntaxNode),
    Silent,
}

/// What holds the declarations of a bare name.
const OWNERS: [&str; 5] = ["functionDeclaration", "functionLiteral", "anonymousFunction", "classDeclaration", "objectDeclaration"];

/// Where one name is declared: the span of what holds the declaration, and what it says.
type Declaration<'a> = (Span, Declared<'a>);

/// The declarations of a file, by name: values apart from functions.
pub(super) struct Nullables<'a> {
    values: HashMap<String, Vec<Declaration<'a>>>,
    functions: HashMap<String, Vec<Declaration<'a>>>,
}

/// The type written after the `:` of a declaration.
fn written(node: &SyntaxNode) -> Option<Declared<'_>> {
    let colon = node.children.iter().position(|c| text(c) == ":")?;
    let ty = node.children[colon..].iter().find(|c| c.kind == "type")?;
    Some(Declared::Written(text(ty).ends_with('?')))
}

impl<'a> Nullables<'a> {
    /// The declarations under `root`.
    pub(super) fn of(root: &'a SyntaxNode) -> Self {
        let mut found = Self { values: HashMap::new(), functions: HashMap::new() };
        let wanted = |kind: &str| matches!(kind, "variableDeclaration" | "parameter" | "classParameter" | "functionDeclaration");
        for visit in visits(root, &wanted) {
            let owner = visit.ancestors.iter().rev().find(|a| OWNERS.contains(&a.kind.as_str()));
            let owner = owner.map_or(root.span, |owner| owner.span);
            found.declare(visit.node, visit.ancestors.last().copied(), owner);
        }
        found
    }

    fn declare(&mut self, node: &'a SyntaxNode, parent: Option<&'a SyntaxNode>, owner: Span) {
        let function = node.kind == "functionDeclaration";
        let name = if function { child(node, "identifier") } else { child(node, "simpleIdentifier") };
        let Some(name) = name else { return };
        let initializer = parent.filter(|p| p.kind == "propertyDeclaration").and_then(|p| child(p, "expression"));
        let declared = written(node)
            .or_else(|| initializer.map(Declared::Initialized))
            .unwrap_or(Declared::Silent);
        let into = if function { &mut self.functions } else { &mut self.values };
        into.entry(text(name)).or_default().push((owner, declared));
    }

    fn says_nullable(&self, declared: &Declared<'a>, steps: usize) -> bool {
        match declared {
            Declared::Written(nullable) => *nullable,
            Declared::Initialized(value) => self.value(value, false, steps + 1),
            Declared::Silent => false,
        }
    }

    /// Whether every declaration the use at `at` can mean is nullable: for a bare name those of the
    /// innermost holder around the use, and for a member every one of the file.
    fn all(&self, declarations: &HashMap<String, Vec<Declaration<'a>>>, name: &str, at: Option<Span>, steps: usize) -> bool {
        let Some(list) = declarations.get(name).filter(|_| steps < MAX_STEPS) else { return false };
        let around = |owner: &Span, at: Span| owner.start_offset() <= at.start_offset() && at.end_offset() <= owner.end_offset();
        let inner = at.and_then(|at| {
            list.iter().map(|(owner, _)| owner).filter(|owner| around(owner, at)).max_by_key(|owner| owner.start_offset())
        });
        list.iter()
            .filter(|(owner, _)| inner.is_none_or(|inner| owner == inner))
            .all(|(_, declared)| self.says_nullable(declared, steps))
    }

    /// Whether the value of `node` may be `null`.
    pub(super) fn may_be_null(&self, node: &SyntaxNode) -> bool {
        self.value(node, false, 0)
    }

    /// `member` says the value is the step after a `.`.
    fn value(&self, node: &SyntaxNode, member: bool, steps: usize) -> bool {
        if node.kind == POSTFIX && node.children.len() == 1 && member {
            return self.all(&self.values, &text(node), None, steps);
        }
        let node = operand(node);
        match node.kind.as_str() {
            "simpleIdentifier" => self.all(&self.values, &text(node), Some(node.span), steps),
            "literalConstant" => text(node) == "null",
            "parenthesizedExpression" => child(node, "expression").is_some_and(|inner| self.value(inner, false, steps)),
            "typeRHS" => node.children.iter().any(|c| text(c) == "as?"),
            "elvisExpression" => node.children.last().is_some_and(|last| self.value(last, false, steps)),
            POSTFIX => self.chain(&node.children, member, steps),
            _ => false,
        }
    }

    /// A chain of postfix operations, whose `.name` steps hold the rest of the chain: `!!` ends the
    /// doubt, a `?.` step or an index starts it, and otherwise the last name or call says.
    fn chain(&self, parts: &[SyntaxNode], member: bool, steps: usize) -> bool {
        let Some((last, before)) = parts.split_last() else { return false };
        if let Some(rest) = child(last, POSTFIX) {
            let safe = child(last, "memberAccessOperator").is_some_and(|dot| text(dot).starts_with('?'));
            return (safe && !text(rest).ends_with("!!")) || self.value(rest, true, steps);
        }
        let last_text = text(last);
        if last_text.starts_with('[') {
            return true;
        }
        let call = child(last, "callSuffix").is_some();
        call && before.last().is_some_and(|callee| self.call(callee, member, steps))
    }

    /// Whether a call of `callee` may give `null`: `map.get(key)`, a `…OrNull` function, or a
    /// function of the file that returns a nullable type.
    fn call(&self, callee: &SyntaxNode, member: bool, steps: usize) -> bool {
        let written = text(callee);
        let name = written.trim_start_matches(['?', '.']);
        let at = (!member).then_some(callee.span);
        name.ends_with("OrNull") || (member && name == "get") || self.all(&self.functions, name, at, steps)
    }
}
