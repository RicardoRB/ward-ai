//! Checks of calls judged by their resolved target, arguments or use of the result.
pub mod api_usage;
pub mod argument_selection;
pub mod call_exempt;
pub mod call_facts;
pub mod call_match;
pub(crate) mod discards;
pub mod function_checks;
pub mod pure_calls;
pub mod result_checks;
pub mod symbol_calls;
pub mod target_facts;
pub mod typed_arguments;
pub mod typed_scope;
pub mod unused_on_purpose;
