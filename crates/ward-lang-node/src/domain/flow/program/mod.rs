//! Whether an expression only holds data that the program itself wrote, as 0.12.x's
//! `NodeProgramData` decides it: string and number constants, and the strings reached through
//! names, parameters and loops from arrays and objects of such constants, in the file or in files
//! it imports. Request data cannot be among them, because a name that holds an array or an object
//! counts only when nothing can change it (see `seal`), and a parameter counts only when every call
//! of its function is known and passes such data (see `bindings`).

mod bindings;
mod files;
mod roles;
mod seal;
mod shapes;
mod values;

use super::values::{numeric_member, numeric_operator, template_expression, template_of, unary_or_call};
use crate::domain::syntax::{parts, text};
use files::{FileId, Files, OWN};
use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use values::Values;
use ward_analysis_api::domain::ir::{SourceUnit, SyntaxNode};
use ward_analysis_engine::domain::check::RelatedFile;

const MAX_DEPTH: usize = 24;
/// The steps the analysis may take for one file, which bounds its work.
const STEPS: usize = 200_000;

/// An expression of a file that stands for a value.
#[derive(Debug, Clone, Copy)]
pub(super) struct Term<'x> {
    file: FileId,
    expression: &'x SyntaxNode,
}

/// The terms of the values of an expression; `None` when the analysis cannot tell.
type Terms<'x> = Option<Vec<Term<'x>>>;

/// The files of the analysis, the steps left, and the bindings found sealed in each file.
pub(super) struct Program<'a> {
    files: Files<'a>,
    budget: Cell<usize>,
    solved: RefCell<HashMap<FileId, HashSet<String>>>,
    solving: RefCell<Vec<FileId>>,
}

impl Program<'_> {
    /// Counts one step; false once the budget is spent.
    fn spend(&self) -> bool {
        let left = self.budget.get();
        self.budget.set(left.saturating_sub(1));
        left > 0
    }
}

/// The program-data analysis of one file and the files it depends on.
pub(crate) struct NodeProgramData<'a> {
    program: Program<'a>,
}

impl<'a> NodeProgramData<'a> {
    /// The analysis of `unit`, whose tree is `root`, over the files it depends on.
    pub(crate) fn new(unit: &'a SourceUnit, root: &'a SyntaxNode, related: &'a [Arc<RelatedFile>]) -> Self {
        Self {
            program: Program {
                files: Files::new(unit, root, related),
                budget: Cell::new(STEPS),
                solved: RefCell::new(HashMap::new()),
                solving: RefCell::new(Vec::new()),
            },
        }
    }

    /// Whether the expression, written in the file with the sink, only holds program data;
    /// `fallback` decides the expressions of the file that the analysis does not follow.
    pub(crate) fn holds(&self, expression: &SyntaxNode, fallback: &dyn Fn(&SyntaxNode) -> bool) -> bool {
        let reading = Reading {
            values: Values::new(&self.program),
            fallback,
        };
        reading.holds(OWN, expression, 0)
    }
}

/// One question to the analysis.
struct Reading<'p, 'a, 'f> {
    values: Values<'p, 'a>,
    fallback: &'f dyn Fn(&SyntaxNode) -> bool,
}

impl Reading<'_, '_, '_> {
    fn holds(&self, file: FileId, expression: &SyntaxNode, depth: usize) -> bool {
        if depth > MAX_DEPTH {
            return false;
        }
        let terms = self.values.of(file, expression, depth);
        if terms.is_some_and(|terms| terms.iter().all(|term| self.deep(term, depth + 1))) {
            return true;
        }
        file == OWN && (self.fallback)(expression)
    }

    /// Whether the parts of the value that a term stands for are program data too.
    fn deep(&self, term: &Term<'_>, depth: usize) -> bool {
        let expression = term.expression;
        if expression.kind == shapes::PROPERTY {
            return true;
        }
        let inner = parts(expression);
        match inner.len() {
            1 => self.literal(term, inner[0], depth),
            3 => self.binary(term, &inner, depth),
            _ => self.call(term, depth),
        }
    }

    fn literal(&self, term: &Term<'_>, part: &SyntaxNode, depth: usize) -> bool {
        let file = term.file;
        match part.kind.as_str() {
            "literal" => template_of(term.expression).is_none_or(|template| {
                parts(template)
                    .into_iter()
                    .filter_map(template_expression)
                    .all(|hole| self.holds(file, hole, depth))
            }),
            "arrayLiteral" => shapes::elements(part).is_some_and(|items| items.iter().all(|item| self.holds(file, item, depth))),
            "objectLiteral" => shapes::values(term).is_some_and(|items| items.iter().all(|item| self.holds(file, item, depth))),
            "anonymousFunction" => true,
            _ => false,
        }
    }

    fn binary(&self, term: &Term<'_>, inner: &[&SyntaxNode], depth: usize) -> bool {
        let operator = text(inner[1]);
        if operator == "+" {
            return self.holds(term.file, inner[0], depth) && self.holds(term.file, inner[2], depth);
        }
        numeric_operator(&operator) || shapes::member(term.expression).is_some_and(|member| numeric_member(&member.name))
    }

    fn call(&self, term: &Term<'_>, depth: usize) -> bool {
        match shapes::call(term.expression) {
            Some(call) => {
                bindings::pure(&self.values.program.files, term.file, &call)
                    && call
                        .arguments
                        .iter()
                        .all(|argument| self.holds(term.file, shapes::value_of(argument), depth))
            }
            None => {
                let inner = parts(term.expression);
                inner.len() >= 2 && unary_or_call(&inner)
            }
        }
    }
}
