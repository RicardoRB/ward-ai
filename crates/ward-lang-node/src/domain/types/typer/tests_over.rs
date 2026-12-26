//! The tests that surely hold where a name is used: the branches the use sits in, the earlier
//! statements that leave, and the `case` of a `switch`.

use super::narrowing::statements;
use super::Typer;
use crate::domain::types::exprs::SINGLE;
use crate::domain::types::tree::{child, parts, text};
use ward_analysis_api::domain::ir::SyntaxNode;

const IF: &str = "ifStatement";
const SEQUENCE: &str = "expressionSequence";
const STATEMENT_LISTS: [&str; 2] = ["statementList", "sourceElements"];
const CLAUSES: [&str; 2] = ["caseClause", "defaultClause"];
/// Where the condition and the branches sit among the parts of `if (c) a else b`.
const CONDITION_AT: usize = 2;
const THEN_AT: usize = 4;
const ELSE_AT: usize = 6;

/// One test of the code around a use of a name.
pub(super) enum Test<'t> {
    /// A condition and the outcome it had.
    Condition(&'t SyntaxNode, bool),
    /// The subject of a `switch` and the `case` values it equals one of, or none of.
    Cases(&'t SyntaxNode, Vec<&'t SyntaxNode>, bool),
}

impl<'t> Typer<'t> {
    /// The tests that hold at `node`, outermost first.
    pub(super) fn tests_over(&self, node: &'t SyntaxNode) -> Vec<Test<'t>> {
        let mut found = Vec::new();
        let mut current = node;
        while let Some(parent) = self.model.parent(current) {
            // a declared function is hoisted, so the tests around it do not hold inside
            if parent.kind == "functionDeclaration" {
                break;
            }
            let mut here = if STATEMENT_LISTS.contains(&parent.kind.as_str()) {
                let earlier = parent.children.iter().take_while(|each| !std::ptr::eq(*each, current));
                earlier.flat_map(|each| self.after_leaving(each)).collect()
            } else if CLAUSES.contains(&current.kind.as_str()) {
                self.clause(current).into_iter().collect()
            } else {
                inside(parent, current).into_iter().collect::<Vec<_>>()
            };
            here.append(&mut found);
            found = here;
            current = parent;
        }
        found
    }

    /// What holds after `element`, when it is an `if` with a branch that leaves.
    fn after_leaving(&self, element: &'t SyntaxNode) -> Vec<Test<'t>> {
        let mut statement = element;
        while statement.kind != IF {
            let [only] = parts(statement)[..] else { return Vec::new() };
            statement = only;
        }
        let inner = parts(statement);
        let Some(&condition) = inner.get(CONDITION_AT) else { return Vec::new() };
        let leaves = |at: usize| inner.get(at).is_some_and(|branch| self.leaves(branch, false));
        let (outcome, other) = match (leaves(THEN_AT), leaves(ELSE_AT)) {
            (true, _) => (false, ELSE_AT),
            (false, true) => (true, THEN_AT),
            (false, false) => return Vec::new(),
        };
        let mut found = vec![Test::Condition(condition, outcome)];
        found.extend(inner.get(other).map(|branch| self.after_leaving(branch)).unwrap_or_default());
        found
    }

    /// The values the subject of the `switch` equals, or does not, in `clause`.
    fn clause(&self, clause: &'t SyntaxNode) -> Option<Test<'t>> {
        let mut block = self.model.parent(clause)?;
        if block.kind == "caseClauses" {
            block = self.model.parent(block)?;
        }
        let subject = child(self.model.parent(block)?, SEQUENCE)?;
        let clauses: Vec<&SyntaxNode> = parts(block)
            .into_iter()
            .flat_map(|part| if part.kind == "caseClauses" { parts(part) } else { vec![part] })
            .filter(|part| CLAUSES.contains(&part.kind.as_str()))
            .collect();
        let at = clauses.iter().position(|each| std::ptr::eq(*each, clause))?;
        // the clauses that run on into this one
        let first = (0..at).rev().take_while(|&earlier| !statements(clauses[earlier]).into_iter().any(|each| self.leaves(each, false))).last().unwrap_or(at);
        let reaching = &clauses[first..=at];
        let value = |clause: &&'t SyntaxNode| child(clause, SEQUENCE);
        if reaching.iter().all(|each| each.kind == "caseClause") {
            return Some(Test::Cases(subject, reaching.iter().filter_map(value).collect(), true));
        }
        // in the `default`, or running on from a case into it: none of the other cases
        let others = clauses.iter().filter(|each| !reaching.iter().any(|reached| std::ptr::eq(*reached, **each)));
        Some(Test::Cases(subject, others.filter_map(value).collect(), false))
    }
}

/// What holds in `current` because `parent` branches to it.
fn inside<'t>(parent: &'t SyntaxNode, current: &SyntaxNode) -> Option<Test<'t>> {
    let inner = parts(parent);
    let is = |at: usize| inner.get(at).is_some_and(|&part| std::ptr::eq(part, current));
    let condition = |at: usize, outcome| inner.get(at).map(|&condition| Test::Condition(condition, outcome));
    match parent.kind.as_str() {
        IF if is(THEN_AT) => condition(CONDITION_AT, true),
        IF if is(ELSE_AT) => condition(CONDITION_AT, false),
        "iterationStatement" if inner.first().is_some_and(|&first| text(first) == "while") && is(inner.len().wrapping_sub(1)) => {
            condition(CONDITION_AT, true)
        }
        SINGLE => operand(&inner, is, condition),
        _ => None,
    }
}

/// Where the second branch sits among the parts of `c ? a : b`.
const OTHERWISE_AT: usize = 4;

/// The test that guards an operand of `&&`, `||` or `?:`.
fn operand<'t>(
    inner: &[&'t SyntaxNode],
    is: impl Fn(usize) -> bool,
    condition: impl Fn(usize, bool) -> Option<Test<'t>>,
) -> Option<Test<'t>> {
    match inner {
        [_, operator, _] if is(2) && text(operator) == "&&" => condition(0, true),
        [_, operator, _] if is(2) && text(operator) == "||" => condition(0, false),
        [_, question, _, _, _] if text(question) == "?" && is(2) => condition(0, true),
        [_, question, _, _, _] if text(question) == "?" && is(OTHERWISE_AT) => condition(0, false),
        _ => None,
    }
}
