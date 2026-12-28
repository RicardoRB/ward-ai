//! Checks for signs of code that is hard to change in TypeScript and JavaScript: promise
//! rejections that vanish, classes with many methods, boolean flag parameters and commented-out
//! code (#1343).
pub mod commented_out_code;
pub(crate) mod flag_callers;
pub mod flag_parameter;
pub mod method_limit;
pub mod swallowed_rejection;
mod tree;
