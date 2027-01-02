//! Checks of branches, loops and conditions.
pub mod branches;
pub mod conditional_trace;
pub mod foreach;
pub(crate) mod foreach_mutation;
pub mod lazy_loops;
pub mod loop_allocation;
pub mod loop_calls;
pub mod loop_concatenation;
pub mod non_terminating_loop;
