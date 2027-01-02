//! The flow checks of TypeScript and JavaScript rules.

mod array_callback;
mod array_receiver;
mod completion;
mod constructor_super;
mod getter_return;
pub(in crate::domain::checks) mod support;
mod unreachable_super;
mod unsafe_value;

pub use array_callback::*;
pub use constructor_super::*;
pub use getter_return::*;
pub use unreachable_super::*;
pub use unsafe_value::*;
