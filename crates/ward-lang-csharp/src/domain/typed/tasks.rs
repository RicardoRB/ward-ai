//! The rules on `Task` calls: `Task.WhenAll` or `Task.WaitAll` given one task
//! (`when-all-or-wait-all-single-task`), and `ConfigureAwait(ConfigureAwaitOptions.SuppressThrowing)`
//! on a `Task<TResult>` (`configure-await-suppress-throwing-on-task-result`). The argument must be a
//! known task, and the receiver a known `Task<TResult>`.

use super::library::{FACT_KINDS, core, member_calls, type_of};
use crate::domain::syntax::text;
use ward_analysis_api::domain::ir::{Span, SyntaxNode};
use ward_analysis_api::domain::types::UnitTypeFacts;
use super::Entry;
use ward_analysis_api::domain::types::FactKind;

/// The typed rules of this module, by name.
pub(super) const RULES: &[(&str, Entry)] = &[
    ("when-all-or-wait-all-single-task", (KINDS, &[FactKind::Type], single_task)),
    ("configure-await-suppress-throwing-on-task-result", (KINDS, &[FactKind::Type], suppress_throwing_on_result)),
];

pub(super) const KINDS: &[&str] = FACT_KINDS;
const TASK: &str = "System.Threading.Tasks.Task";

pub(super) fn single_task(root: &SyntaxNode, types: &UnitTypeFacts) -> Vec<Span> {
    member_calls(root)
        .into_iter()
        .filter(|c| matches!(c.name.as_str(), "WhenAll" | "WaitAll") && matches!(text(c.receiver).as_str(), "Task" | "System.Threading.Tasks.Task"))
        .filter(|c| c.args.len() == 1 && type_of(types, c.args[0]).is_some_and(|t| t.name == TASK && t.array_depth == 0))
        .map(|c| c.node.span)
        .collect()
}

pub(super) fn suppress_throwing_on_result(root: &SyntaxNode, types: &UnitTypeFacts) -> Vec<Span> {
    member_calls(root)
        .into_iter()
        .filter(|c| c.name == "ConfigureAwait" && c.args.len() == 1)
        .filter(|c| type_of(types, c.receiver).is_some_and(|t| t.name == TASK && t.array_depth == 0 && t.arguments.len() == 1))
        .filter(|c| text(core(c.args[0])).split('|').any(|part| part.trim_start_matches("System.Threading.Tasks.") == "ConfigureAwaitOptions.SuppressThrowing"))
        .map(|c| c.node.span)
        .collect()
}
