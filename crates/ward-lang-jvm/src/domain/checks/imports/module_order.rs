//! The order of module directives and of module imports.
use crate::domain::checks::imports::import_order::lines_of;
use crate::domain::checks::imports::import_declarations::all_imports;
use crate::domain::checks::finder_checks::{FindBoxed, Hit};
use std::collections::BTreeSet;
use ward_analysis_api::domain::ir::Span;
use ward_analysis_engine::domain::check::{leaf_text, leaves, visits};

const MODULE: &str = "moduleDeclaration";
const DIRECTIVE: &str = "moduleDirective";

fn blank_between(lines: &[String], after: usize, before: usize) -> usize {
    ((after + 1)..before)
        .filter(|line| lines.get(line - 1).is_some_and(|l| l.trim().is_empty()))
        .count()
}

/// The directives of each module in the listed order, one block per kind; with `separation`,
/// one blank line between blocks and none inside one. `{value}` is the directive keyword.
pub fn module_directive_order(order: Vec<String>, separation: bool) -> FindBoxed {
    Box::new(move |root, unit| {
        let lines = lines_of(unit);
        let mut hits = Vec::new();
        for module in visits(root, &|kind| kind == MODULE) {
            let mut state = Directives::default();
            for node in module.node.children.iter().filter(|c| c.kind == DIRECTIVE) {
                let keyword = leaves(node)
                    .first()
                    .map(|l| leaf_text(l).to_owned())
                    .unwrap_or_default();
                let Some(rank) = order.iter().position(|k| *k == keyword) else {
                    continue;
                };
                let flagged = state.takes(rank, &keyword, node.span, separation, &lines);
                if flagged {
                    hits.push(Hit::with(node.span, keyword.clone()));
                }
            }
        }
        hits
    })
}

#[derive(Default)]
struct Directives {
    highest: Option<usize>,
    previous: Option<(String, Span)>,
    seen: BTreeSet<String>,
}

impl Directives {
    /// Whether the directive is misplaced; records it as the previous one.
    fn takes(
        &mut self,
        rank: usize,
        keyword: &str,
        span: Span,
        separation: bool,
        lines: &[String],
    ) -> bool {
        let out_of_order = self.highest.is_some_and(|highest| rank < highest);
        self.highest = self.highest.max(Some(rank));
        let flagged = out_of_order || self.badly_placed(keyword, span, separation, lines);
        self.previous = Some((keyword.to_owned(), span));
        flagged
    }

    fn badly_placed(&mut self, keyword: &str, span: Span, separation: bool, lines: &[String]) -> bool {
        let blank = self.previous.as_ref().and_then(|(_, before)| {
            (!lines.is_empty()).then(|| blank_between(lines, before.end_line(), span.start_line()))
        });
        let same = self.previous.as_ref().is_some_and(|(word, _)| word == keyword);
        if same {
            return separation && blank.is_some_and(|count| count > 0);
        }
        let repeated = !self.seen.insert(keyword.to_owned());
        repeated || (separation && blank.is_some_and(|count| count != 1))
    }
}

/// Where module imports sit relative to the other imports.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ModulePlacement {
    /// Above the other imports.
    Top,
    /// Below the other imports.
    Bottom,
}

/// Module imports above the other imports (`Top`) or below them (`Bottom`), sorted by name, and with
/// `separated` a blank line between the two groups. `{value}` is the imported name.
pub fn module_import_order(placement: ModulePlacement, separated: bool) -> FindBoxed {
    Box::new(move |root, unit| {
        let lines = lines_of(unit);
        let all = all_imports(root);
        let last_type = all.iter().rposition(|(_, module)| !module);
        let mut hits = Vec::new();
        let mut saw_type = false;
        let mut previous_module: Option<&str> = None;
        for (index, (import, module)) in all.iter().enumerate() {
            let misplaced = *module
                && match placement {
                    ModulePlacement::Top => saw_type,
                    ModulePlacement::Bottom => last_type.is_some_and(|last| index < last),
                };
            let unsorted = *module && previous_module.is_some_and(|before| before > &import.name[..]);
            let split = index > 0
                && separated
                && all[index - 1].1 != *module
                && !lines.is_empty()
                && blank_between(&lines, all[index - 1].0.span.end_line(), import.span.start_line())
                == 0;
            if misplaced || unsorted || split {
                hits.push(Hit::with(import.span, import.name.clone()));
            }
            saw_type |= !*module;
            if *module {
                previous_module = Some(&import.name);
            }
        }
        hits
    })
}
