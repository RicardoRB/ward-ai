//! The eslint checks of TypeScript and JavaScript rules: the checks that only the ESLint core
//! rules use.

pub mod accessors;
pub mod caught;
mod delays;
pub mod empty;
pub mod enums;
pub mod errors;
pub mod functions;
pub mod imports;
pub mod loops;
pub mod negation;
pub mod optional_chaining;
pub mod returns;
pub mod strict;
pub mod strings;
mod streams;
mod subtests;
pub mod this_use;
mod tree;
pub mod unused;
