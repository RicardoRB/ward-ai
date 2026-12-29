//! The classes a class of the file inherits from, when the file holds all of them: bases declared
//! here, `object`, a few built-in exceptions and the typing and `abc` bases that add no attribute.
use super::attribute_definitions::ClassFacts;
use super::helpers::unwrap_any;
use super::name_table::{Bind, NameTable};
use std::collections::{BTreeSet, HashMap};
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::{Visit, text};

/// Bases that define no attribute; the subscripted ones are the typing generics.
const PLAIN_BASES: [&str; 5] =
    ["typing.Generic", "typing.Protocol", "typing_extensions.Generic", "typing_extensions.Protocol", "abc.ABC"];
/// Built-in exceptions that add nothing to the attributes every exception has. The others, such as
/// `OSError`, have attributes of their own, so their subclasses are not judged.
const EXCEPTIONS: [&str; 11] = [
    "BaseException", "Exception", "ValueError", "TypeError", "RuntimeError", "KeyError", "LookupError",
    "IndexError", "ArithmeticError", "NotImplementedError", "AssertionError",
];
const EXCEPTION_ATTRIBUTES: [&str; 6] =
    ["args", "__cause__", "__context__", "__traceback__", "__suppress_context__", "__notes__"];
/// Class decorators that add no instance attribute beyond the fields the body declares.
const DECORATORS: [&str; 4] =
    ["dataclasses.dataclass", "typing.final", "typing.runtime_checkable", "functools.total_ordering"];

/// A class with everything it inherits from.
pub(super) struct Lineage<'a, 't> {
    pub(super) classes: Vec<&'a ClassFacts<'t>>,
    pub(super) builtin_attributes: BTreeSet<String>,
}

pub(super) struct Hierarchy<'a, 't> {
    table: &'a NameTable<'t>,
    classes: &'a [Visit<'t>],
    facts: &'a [ClassFacts<'t>],
    by_start: HashMap<usize, usize>,
}

impl<'a, 't> Hierarchy<'a, 't> {
    pub(super) fn new(table: &'a NameTable<'t>, classes: &'a [Visit<'t>], facts: &'a [ClassFacts<'t>]) -> Self {
        let by_start = classes.iter().enumerate().map(|(at, v)| (v.node.span.start_offset(), at)).collect();
        Self { table, classes, facts, by_start }
    }

    /// `None` when some class of the hierarchy is not known, so it may define any attribute.
    pub(super) fn lineage(&self, index: usize) -> Option<Lineage<'a, 't>> {
        let mut lineage = Lineage { classes: Vec::new(), builtin_attributes: BTreeSet::new() };
        let mut seen = BTreeSet::new();
        let mut pending = vec![index];
        while let Some(at) = pending.pop() {
            if !seen.insert(at) {
                continue;
            }
            let class = &self.facts[at];
            if class.open || !self.decorators_known(&self.classes[at]) {
                return None;
            }
            lineage.classes.push(class);
            self.add_bases(&self.classes[at], &mut pending, &mut lineage)?;
        }
        Some(lineage)
    }

    fn add_bases(&self, class: &Visit<'t>, pending: &mut Vec<usize>, lineage: &mut Lineage<'a, 't>) -> Option<()> {
        let scope = self.table.scope_at(&class.ancestors);
        for argument in base_arguments(class.node) {
            match argument.children.as_slice() {
                [keyword, equals, value] if text(equals) == "=" => {
                    let metaclass = text(keyword) == "metaclass"
                        && self.table.imported(scope, &text(value)).as_deref() == Some("abc.ABCMeta");
                    metaclass.then_some(())?;
                }
                [base] => self.add_base(scope, base, pending, lineage)?,
                _ => return None,
            }
        }
        Some(())
    }

    fn add_base(&self, scope: usize, base: &SyntaxNode, pending: &mut Vec<usize>, lineage: &mut Lineage<'a, 't>) -> Option<()> {
        let node = unwrap_any(base);
        let parts: &[SyntaxNode] = if node.kind == "atom_expr" { &node.children } else { std::slice::from_ref(node) };
        let subscripted = parts.last()?.children.first().is_some_and(|c| text(c) == "[") && parts.len() > 1;
        let named = &parts[..parts.len() - usize::from(subscripted)];
        let name: String = named.iter().map(text).collect();
        match self.table.lookup(scope, &name) {
            Some([Bind::Class { node, direct: true }]) => {
                pending.push(*self.by_start.get(&node.span.start_offset())?);
            }
            // A dotted name is not bound as a whole: only an import can explain its head.
            None if self.table.is_builtin(scope, &name) && !name.contains('.') => {
                if EXCEPTIONS.contains(&name.as_str()) {
                    lineage.builtin_attributes.extend(EXCEPTION_ATTRIBUTES.map(str::to_owned));
                } else {
                    (name == "object").then_some(())?;
                }
            }
            _ => {
                let imported = self.table.imported(scope, &name)?;
                PLAIN_BASES.contains(&imported.as_str()).then_some(())?;
            }
        }
        Some(())
    }

    fn decorators_known(&self, class: &Visit<'t>) -> bool {
        let Some(decorated) = class.ancestors.last().filter(|parent| parent.kind == "decorated") else {
            return true;
        };
        let scope = self.table.scope_at(&class.ancestors);
        super::helpers::decorator_names(decorated)
            .iter()
            .all(|name| self.table.imported(scope, name).is_some_and(|full| DECORATORS.contains(&full.as_str())))
    }
}

/// The arguments between the parentheses of a class header.
fn base_arguments(class: &SyntaxNode) -> Vec<&SyntaxNode> {
    class
        .children
        .iter()
        .filter(|c| c.kind == "arglist" || c.kind == "argument")
        .flat_map(|c| if c.kind == "arglist" { c.children.iter().collect() } else { vec![c] })
        .filter(|c| c.kind == "argument")
        .collect()
}
