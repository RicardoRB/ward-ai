//! Checks of branches, loops and conditions.
pub mod branches;
pub mod conditional_trace;
pub mod control_braces;
pub mod empty_ifs;
pub mod foreach;
pub(crate) mod foreach_mutation;
pub mod lazy_loops;
pub mod literal_conditions;
pub mod loop_allocation;
pub mod loop_calls;
pub mod loop_concatenation;
pub mod loop_endings;
pub mod loop_patterns;
pub mod loop_variables;
pub mod non_terminating_loop;
