//! The eslint checks of TypeScript and JavaScript rules: the checks that only the ESLint core
//! rules use.

pub mod caught;
pub mod errors;
pub mod functions;
pub mod negation;
pub mod optional_chaining;
pub mod strict;
mod tree;
pub mod unused;
