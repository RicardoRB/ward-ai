//! The type that the file writes for the variable a name stands for, resolved by scope. The names
//! of a tree are resolved once, and only when a match asks for one.

use super::offsets::Offsets;
use crate::domain::scopes::CSharpScopes;
use crate::domain::syntax::{child, text};
use std::cell::OnceCell;
use std::collections::HashMap;
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_api::domain::scope::BindingKind;

pub(super) struct Declarations<'a> {
    tree: &'a SyntaxNode,
    offsets: &'a Offsets<'a>,
    /// The offset of the declaration of each variable used, by the offset of the use.
    used: OnceCell<HashMap<usize, usize>>,
}

impl<'a> Declarations<'a> {
    pub(super) fn new(tree: &'a SyntaxNode, offsets: &'a Offsets<'a>) -> Self {
        Self { tree, offsets, used: OnceCell::new() }
    }

    /// The type written before the declaration of the name used at the offset `at`: a parameter, a
    /// local, a field or a property that this file declares. A name from another file has none.
    pub(super) fn written_type(&self, at: usize) -> Option<&'a str> {
        let declared = *self.used().get(&at)?;
        type_ending(self.offsets.text().get(..self.offsets.byte(declared)?)?)
    }

    /// The tokens of what the declaration of the local used at `at` gives it, none where it is
    /// declared without a value, as by `foreach` or `out var`.
    pub(super) fn initializer(&self, at: usize) -> Option<String> {
        initializer_at(self.tree, *self.used().get(&at)?)
    }

    /// Whether the name used at `at` is declared with the type `written`.
    pub(super) fn has_type(&self, at: usize, written: &str) -> bool {
        self.written_type(at).is_some_and(|found| found == written)
    }

    fn used(&self) -> &HashMap<usize, usize> {
        self.used.get_or_init(|| {
            let variable = |kind| matches!(kind, BindingKind::Variable | BindingKind::Parameter | BindingKind::Constant);
            CSharpScopes::of(self.tree)
                .references()
                .iter()
                .filter_map(|reference| {
                    let binding = reference.resolved.as_ref().filter(|binding| variable(binding.kind))?;
                    Some((reference.span.start_offset(), binding.declaration.start_offset()))
                })
                .collect()
        })
    }
}

/// The value of the local variable whose name starts at the offset `declared`.
fn initializer_at(node: &SyntaxNode, declared: usize) -> Option<String> {
    let names = |part: &SyntaxNode| part.span.start_offset() == declared;
    if node.kind == "local_variable_declarator" && child(node, "identifier").is_some_and(names) {
        return child(node, "local_variable_initializer").map(text);
    }
    let around = |part: &&SyntaxNode| part.span.start_offset() <= declared && declared < part.span.end_offset();
    node.children.iter().filter(around).find_map(|part| initializer_at(part, declared))
}

/// The last type written in `before`, with its qualifier, type arguments and array brackets.
fn type_ending(before: &str) -> Option<&str> {
    let trimmed = before.trim_end();
    if trimmed.len() == before.len() {
        return None;
    }
    let mut depth = 0_usize;
    let mut start = trimmed.len();
    for (at, c) in trimmed.char_indices().rev() {
        match c {
            '>' | ']' => depth += 1,
            '<' | '[' => depth = depth.checked_sub(1)?,
            _ if depth > 0 => {}
            _ if c.is_alphanumeric() || matches!(c, '_' | '.' | '?') => {}
            _ => break,
        }
        start = at;
    }
    trimmed.get(start..).filter(|found| !found.is_empty() && depth == 0)
}

#[cfg(test)]
mod tests {
    use super::type_ending;

    #[test]
    fn the_type_before_a_name_keeps_its_arguments_and_brackets() {
        let found = [("(Mode ", "Mode"), ("x, N.Mode ", "N.Mode"), ("{ int[] ", "int[]"), ("(Dictionary<int, string> ", "Dictionary<int, string>"), ("; int? ", "int?")];
        for (before, expected) in found {
            assert_eq!(type_ending(before), Some(expected), "{before}");
        }
        assert_eq!(type_ending("(Mode"), None);
    }
}
