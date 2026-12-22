//! The one narrowed type the facts read: `never`, after every member of a union of literals is
//! ruled out, by the cases before a `default` or by earlier tests that leave.

use super::narrowing::statements;
use super::{FUNCTION_KINDS, Typer};
use crate::domain::types::instantiate::{Subst, apply};
use crate::domain::types::model::{DeclKind, TsType};
use crate::domain::types::tree::{child, parts, text};
use std::collections::BTreeSet;
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_api::domain::scope::{Binding, ReferenceAccess};

const IF: &str = "ifStatement";
const SEQUENCE: &str = "expressionSequence";
const STATEMENT_LISTS: [&str; 2] = ["statementList", "sourceElements"];
const DEFAULT: &str = "defaultClause";
/// Where the condition and the first branch sit among the parts of `if (c) a`.
const CONDITION_AT: usize = 2;
const THEN_AT: usize = 4;
/// How many aliases and unions a literal type is read through.
const MAX_DEPTH: usize = 8;

impl<'t> Typer<'t> {
    /// Whether `declared` is a union of literals and every member is ruled out at `node`, by the
    /// cases before a `default` or by the earlier `if (name === ...) return` statements.
    pub(super) fn exhausted(&self, node: &'t SyntaxNode, binding: &Binding, declared: &TsType) -> bool {
        let Some(members) = literals(declared, 0) else { return false };
        let assigned = self.model.references_to(binding).any(|reference| {
            reference.access == ReferenceAccess::Write && reference.span != binding.declaration
        });
        if assigned {
            return false;
        }
        let mut ruled_out = BTreeSet::new();
        let mut current = node;
        while let Some(parent) = self.model.parent(current) {
            if FUNCTION_KINDS.contains(&parent.kind.as_str()) {
                break;
            }
            if current.kind == DEFAULT {
                ruled_out.extend(self.cases_before(current, binding));
            }
            if STATEMENT_LISTS.contains(&parent.kind.as_str()) {
                let earlier = parent.children.iter().take_while(|each| !std::ptr::eq(*each, current));
                ruled_out.extend(earlier.flat_map(|each| self.excluded_by(each, binding)));
            }
            current = parent;
        }
        members.is_subset(&ruled_out)
    }

    /// The case values of the `switch` on the name that owns `default`, none when a case falls
    /// through into it.
    fn cases_before(&self, default: &SyntaxNode, binding: &Binding) -> Vec<String> {
        let Some(block) = self.model.parent(default) else { return Vec::new() };
        let Some(switch) = self.model.parent(block) else { return Vec::new() };
        let subject = child(switch, SEQUENCE).and_then(|sequence| parts(sequence).first().copied());
        if !subject.is_some_and(|subject| self.names(subject, binding)) {
            return Vec::new();
        }
        let clauses: Vec<&SyntaxNode> = parts(block)
            .into_iter()
            .flat_map(|part| if part.kind == "caseClauses" { parts(part) } else { vec![part] })
            .filter(|part| part.kind == "caseClause" || part.kind == DEFAULT)
            .collect();
        let before = clauses.iter().position(|clause| std::ptr::eq(*clause, default)).and_then(|at| at.checked_sub(1));
        let falls_in = before.is_some_and(|at| !statements(clauses[at]).into_iter().any(|each| self.leaves(each, false)));
        if falls_in {
            return Vec::new();
        }
        let values = clauses.iter().filter(|clause| clause.kind == "caseClause");
        values.filter_map(|clause| child(clause, SEQUENCE)).map(|value| literal(&text(value))).collect()
    }

    /// The values the name cannot have after `element`, an `if` on it that leaves.
    fn excluded_by(&self, element: &'t SyntaxNode, binding: &Binding) -> Vec<String> {
        let mut statement = element;
        while statement.kind != IF {
            let [only] = parts(statement)[..] else { return Vec::new() };
            statement = only;
        }
        let inner = parts(statement);
        let leaves = inner.len() <= THEN_AT + 1 && inner.get(THEN_AT).is_some_and(|then| self.leaves(then, false));
        match inner.get(CONDITION_AT).map(|condition| parts(condition)[..].to_vec()).as_deref() {
            Some([test]) if leaves => self.equal_to(test, binding),
            _ => Vec::new(),
        }
    }

    /// The literals `test` compares the name with, in `name === 'a' || name === 'b'`.
    fn equal_to(&self, test: &SyntaxNode, binding: &Binding) -> Vec<String> {
        let [left, operator, right] = parts(test)[..] else { return Vec::new() };
        match text(operator).as_str() {
            "||" => [self.equal_to(left, binding), self.equal_to(right, binding)].concat(),
            "===" | "==" if self.names(left, binding) => vec![literal(&text(right))],
            "===" | "==" if self.names(right, binding) => vec![literal(&text(left))],
            _ => Vec::new(),
        }
    }

    /// Whether `expression` is the name of `binding` itself.
    fn names(&self, expression: &SyntaxNode, binding: &Binding) -> bool {
        self.model.references_to(binding).any(|reference| reference.span == expression.span)
    }
}

/// A literal as written, with either quote.
fn literal(written: &str) -> String {
    written.replace('\'', "\"")
}

/// The literals `ty` is made of, through its aliases, when it is made of literals, `null` and
/// `undefined` only.
fn literals(ty: &TsType, depth: usize) -> Option<BTreeSet<String>> {
    match ty {
        TsType::Union(members) => {
            let sets = members.iter().map(|member| literals(member, depth + 1));
            sets.collect::<Option<Vec<_>>>().map(|sets| sets.into_iter().flatten().collect())
        }
        TsType::Named(name, args, reference) if args.is_empty() && depth < MAX_DEPTH => {
            let written = name.starts_with(['"', '\'', '-']) || name.starts_with(|first: char| first.is_ascii_digit());
            if written || matches!(name.as_str(), "null" | "undefined") {
                return Some(BTreeSet::from([literal(name)]));
            }
            let sym = reference.as_ref()?.sym()?;
            let alias = sym.of(DeclKind::Alias).first().copied()?;
            literals(&apply(&alias.decl.ty, &Subst::new(), Some(&alias.scope)), depth + 1)
        }
        _ => None,
    }
}
