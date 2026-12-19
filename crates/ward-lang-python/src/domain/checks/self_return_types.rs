//! Methods that return their own instance annotated with their class name.
use super::helpers::of_kinds;
use super::support::Hit;
use super::statement_readers::is_token;
use ward_analysis_api::domain::ir::{SourceUnit, SyntaxNode};
use ward_analysis_engine::domain::check::{leaves, text};

const SELF_RETURNING: [&str; 17] = [
    "__new__", "__enter__", "__aenter__", "__iadd__", "__isub__", "__imul__", "__itruediv__", "__ifloordiv__", "__imod__",
    "__ipow__", "__ilshift__", "__irshift__", "__iand__", "__ixor__", "__ior__", "__imatmul__", "__aiter__",
];

/// A method that returns its own instance, annotated with the name of its class instead of `Self`.
#[must_use]
pub fn non_self_return_type(root: &SyntaxNode, _unit: &SourceUnit) -> Vec<Hit> {
    of_kinds(root, &["funcdef"])
        .into_iter()
        .filter_map(|visit| {
            let function = visit.node;
            let name = text(function.children.get(1)?);
            let class = visit.ancestors.iter().rev().find(|a| matches!(a.kind.as_str(), "funcdef" | "classdef"))?;
            let header: Vec<String> = class.children.iter().take_while(|c| !is_token(c, ":")).flat_map(|c| leaves(c)).map(text).collect();
            let metaclass = header.iter().skip(2).any(|word| word == "type");
            let arrow = function.children.iter().position(|c| is_token(c, "->"))?;
            let annotation = function.children.get(arrow + 1)?;
            let written = text(annotation);
            let class_name = header.get(1)?;
            let names_class = written.trim_matches(|c| c == '"' || c == '\'') == *class_name;
            (class.kind == "classdef" && SELF_RETURNING.contains(&name.as_str()) && !metaclass && names_class)
                .then(|| Hit::at(annotation.span))
        })
        .collect()
}
