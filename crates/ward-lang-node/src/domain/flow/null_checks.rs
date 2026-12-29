//! Marks the null check of a lookup result, as `NodeNullChecks` does: past a branch that exits when
//! `x == null` or `!x`, where `x = await f(k)` assigned `x`, a site named `<null-checked>` says that
//! `k` is a member if `f` returns a value only for members; the check that `x.list.length` is zero
//! leaves a site named `<length-checked>`.

use super::guards::{after, alternatives};
use super::shapes::plain_site;
use crate::domain::syntax::text;
use std::collections::HashMap;
use std::sync::LazyLock;
use ward_analysis_api::domain::ir::{ControlFlowBuilder, FlowSiteKind, Span, SyntaxNode};
use ward_analysis_engine::domain::regex::Builtin;

/// The capture group of the key in `x = f(k)`.
const ARGUMENT_GROUP: usize = 3;

/// The capture groups of the result and of the list in the negated form of the test.
const NEGATED_RESULT_GROUP: usize = 3;
const NEGATED_LIST_GROUP: usize = 4;

const NAME: &str = "([A-Za-z_$][\\w$]*)";
const NULL_CHECKED: &str = "<null-checked>";
const LENGTH_CHECKED: &str = "<length-checked>";

static CALL_ASSIGN: LazyLock<Builtin> = LazyLock::new(|| {
    Builtin::new(&format!(
        "^(?:(?:const|let|var))?{NAME}(?::[^=]+)?=await{NAME}\\({NAME}\\);?$"
    ))
});
static NULL_TEST: LazyLock<Builtin> =
    LazyLock::new(|| Builtin::new(&format!("^(?:{NAME}==null|!{NAME})$")));
static CALL_ASSIGN_ANY: LazyLock<Builtin> = LazyLock::new(|| {
    Builtin::new(&format!(
        "^(?:(?:const|let|var))?{NAME}(?::[^=]+)?=(?:await)?{NAME}\\({NAME}\\);?$"
    ))
});
static EMPTY_TEST: LazyLock<Builtin> = LazyLock::new(|| {
    Builtin::new(&format!(
        "^(?:{NAME}\\.{NAME}\\.length===?0|!{NAME}\\.{NAME}\\.length)$"
    ))
});

/// The call results a body noted, by the name they were assigned to: the callee and the key.
#[derive(Debug, Default)]
pub(super) struct NullChecks {
    lookups: HashMap<String, (String, String)>,
    calls: HashMap<String, (String, String)>,
}

impl NullChecks {
    /// Notes `x = await f(k)` and `x = f(k)`.
    pub(super) fn assigned(&mut self, written: &str) {
        if let Some(call) = CALL_ASSIGN.whole_captures(written) {
            self.lookups.insert(
                call.text(1).to_owned(),
                (call.text(2).to_owned(), call.text(ARGUMENT_GROUP).to_owned()),
            );
        }
        if let Some(any) = CALL_ASSIGN_ANY.whole_captures(written) {
            self.calls.insert(
                any.text(1).to_owned(),
                (any.text(2).to_owned(), any.text(ARGUMENT_GROUP).to_owned()),
            );
        }
    }

    /// Marks each alternative that tests a noted lookup result for null.
    pub(super) fn checked(&self, parts: &[&SyntaxNode], span: Span, flow: &mut ControlFlowBuilder) {
        for part in parts {
            let Some(test) = NULL_TEST.whole_captures(&text(part)) else {
                continue;
            };
            let name = test.get(1).unwrap_or_else(|| test.text(2));
            if let Some((callee, key)) = self.lookups.get(name) {
                let mut site = plain_site(FlowSiteKind::Call, NULL_CHECKED, key, Vec::new(), span);
                site.annotations = vec![callee.clone(), name.to_owned()].into();
                flow.record(Vec::new(), vec![site]);
            }
        }
    }

    /// Marks the checks that the condition failed, at the start of its `else` branch.
    pub(super) fn otherwise(&self, condition: &SyntaxNode, flow: &mut ControlFlowBuilder) {
        self.emptied(&alternatives(condition), after(condition.span), flow);
    }

    /// Marks each alternative that tests the list of a noted call result for emptiness.
    pub(super) fn emptied(&self, parts: &[&SyntaxNode], span: Span, flow: &mut ControlFlowBuilder) {
        for part in parts {
            let Some(test) = EMPTY_TEST.whole_captures(&text(part)) else {
                continue;
            };
            let negated = test.get(1).is_none();
            let (result, list) = if negated {
                (test.text(NEGATED_RESULT_GROUP), test.text(NEGATED_LIST_GROUP))
            } else {
                (test.text(1), test.text(2))
            };
            if let Some((callee, key)) = self.calls.get(result) {
                let mut site =
                    plain_site(FlowSiteKind::Call, LENGTH_CHECKED, key, Vec::new(), span);
                site.annotations = vec![callee.clone(), result.to_owned(), list.to_owned()].into();
                flow.record(Vec::new(), vec![site]);
            }
        }
    }
}
