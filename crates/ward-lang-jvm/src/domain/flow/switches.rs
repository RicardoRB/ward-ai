//! `switch` statements and expressions: one entry block per clause, falling through unless the
//! clause uses an arrow.

use super::guards::constant_labels;
use super::lowering::{BodyLowering, Lowered};
use super::syntax::{all_of, child_of, may_throw, parts, text, unwrap};
use ward_analysis_api::domain::ir::{FlowEdgeKind, SyntaxNode};

const SELECTOR_INDEX: usize = 2;
const CLAUSES_START: usize = 5;
const CLAUSES: [&str; 3] = [
    "switchBlockStatementGroup",
    "switchLabeledRule",
    "switchLabel",
];

fn has_text(clause: &SyntaxNode, wanted: &str) -> bool {
    parts(clause).into_iter().any(|part| text(part) == wanted)
}

/// The labels of a clause: its `case` lines, up to its statements or its rule outcome.
fn labels(clause: &SyntaxNode) -> String {
    parts(clause)
        .into_iter()
        .take_while(|part| part.kind != "switchRuleOutcome" && part.kind != "blockStatement")
        .map(text)
        .collect()
}

impl BodyLowering {
    pub(super) fn switch_on(&mut self, inner: &[&SyntaxNode]) -> Lowered {
        let selector = inner[SELECTOR_INDEX];
        self.flow.add(selector.clone(), may_throw(selector));
        let head = self.flow.current();
        let after = self.flow.new_block();
        self.flow.jumps().push_switch(after);
        let mut has_default = false;
        let mut falls_in = false;
        let mut constant = false;
        let mut lowered = Ok(());
        for clause in &inner[CLAUSES_START..inner.len() - 1] {
            if !CLAUSES.contains(&clause.kind.as_str()) {
                continue;
            }
            let entry = self.flow.new_block();
            self.flow.edge(head, entry, FlowEdgeKind::Normal);
            if falls_in {
                self.flow
                    .edge(self.flow.current(), entry, FlowEdgeKind::Normal);
            }
            self.flow.move_to(entry);
            constant = constant_labels(&labels(clause)) && (!falls_in || constant);
            if constant {
                self.record_selector(selector);
            }
            has_default |= has_text(clause, "default");
            let arrow = has_text(clause, "->");
            lowered = lowered.and_then(|()| self.clause_statements(clause));
            if arrow {
                self.flow
                    .edge(self.flow.current(), after, FlowEdgeKind::Normal);
            }
            falls_in = !arrow;
        }
        self.flow.jumps().pop_frame();
        lowered?;
        self.flow
            .edge(self.flow.current(), after, FlowEdgeKind::Normal);
        if !has_default {
            self.flow.edge(head, after, FlowEdgeKind::Normal);
        }
        self.flow.move_to(after);
        Ok(())
    }

    /// Writes the selector clean at the start of a clause that only constant labels lead to.
    fn record_selector(&mut self, selector: &SyntaxNode) {
        let name = text(unwrap(selector));
        if !self.accesses.is_local(&name) {
            return;
        }
        let clean = self.accesses.clean(&name, selector.span);
        self.flow.record(clean, Vec::new());
    }

    fn clause_statements(&mut self, clause: &SyntaxNode) -> Lowered {
        match clause.kind.as_str() {
            "switchLabeledRule" => {
                let outcome =
                    child_of(clause, "switchRuleOutcome").ok_or("switch rule has no outcome")?;
                match child_of(outcome, "block") {
                    Some(block) => self.block_statements(block),
                    None => all_of(&parts(outcome), "blockStatement")
                        .into_iter()
                        .try_for_each(|s| self.block_statement(s)),
                }
            }
            "switchBlockStatementGroup" => all_of(&parts(clause), "blockStatement")
                .into_iter()
                .try_for_each(|s| self.block_statement(s)),
            _ => Ok(()),
        }
    }
}
