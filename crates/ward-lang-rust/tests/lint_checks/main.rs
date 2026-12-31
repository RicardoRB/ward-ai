//! The Rust checks that compare parts of a file, run on small parsed sources: what each one reports and what it leaves
//! alone.

mod arms;
mod condvar;
mod docs;
mod lifetimes;
mod map_clone;
mod names;
mod recursion;
mod scopes;
mod sql_format;
mod support;
mod type_complexity;
mod wakers;
