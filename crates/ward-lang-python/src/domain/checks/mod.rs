//! The Python checks of the declarative rules: each finds the places in a tree, and the rule's
//! message is reported at each. Registration by name is in `application::checks`.
mod ancestor;
mod batch1;
mod batch2;
mod batch3;
mod batch5;
mod batch7;
mod batch8;
mod batch9;
pub mod bodies;
pub mod class_index;
mod class_protocol;
mod class_rules;
mod docstring;
mod dunder;
mod formats;
mod handlers;
pub mod helpers;
mod logging;
pub mod shapes;
pub mod support;

pub use ancestor::{Boundary, ancestor_check};
pub use batch1::*;
pub use batch2::*;
pub use batch3::*;
pub use batch5::{call_signature, class_hierarchy, class_limit, method_body};
pub use batch7::{consecutive_statements, metaclass_argument, unpacking_count, unused_name};
pub use batch8::*;
pub use batch9::*;
pub use class_protocol::class_protocol;
pub use class_rules::{class_override, same_module_call};
pub use docstring::docstring_check;
pub use dunder::dunder_return;
pub use formats::{dot_format, percent_format};
pub use handlers::{comparison_operator, handler_body};
pub use logging::{logging_args, logging_format, min_max_builtin, module_order, strict_call};
pub use support::{Find, Hit};
