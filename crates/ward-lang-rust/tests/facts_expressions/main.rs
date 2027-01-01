//! The notes and facts rust-analyzer gives for expressions, items, patterns and imports of small
//! projects (#1276, #1280, #1281, #1282), asserted through the `TypeFacts` port.
#[path = "../fact_project/mod.rs"]
mod fact_project;
mod casts;
mod items;
mod lints;
mod packages;
mod pointers;
mod resolution;
mod support;
mod targets;
mod together;
mod typed;
