//! The flow checks of TypeScript and JavaScript rules.

mod array_callback;
mod array_receiver;
mod completion;
mod constructor_super;
mod getter_return;
pub(in crate::domain::checks) mod support;
mod unreachable_super;
mod unsafe_value;

pub use array_callback::{ArrayCallbackOptions, NodeArrayCallbackReturnCheck};
pub use constructor_super::{NodeConstructorSuperCheck, NodeThisBeforeSuperCheck};
pub use getter_return::GetterReturnCheck;
pub use unreachable_super::BiomeUnreachableSuperCheck;
pub use unsafe_value::NodeUnsafeValueCheck;
