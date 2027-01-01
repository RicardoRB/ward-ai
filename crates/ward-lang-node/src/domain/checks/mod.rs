//! The checks of TypeScript and JavaScript rules, one module per family.
pub mod angular;
pub mod angular_order;
pub mod component_exports;
pub mod aria;
pub mod braces;
pub mod classes;
pub mod eslint;
pub mod expressions;
pub mod file_names;
pub mod flow;
pub mod import_order;
pub mod layout;
pub mod lint;
pub mod literals;
pub mod modules;
pub mod npath;
pub mod ordering;
pub mod project;
pub mod react_native;
pub mod readonly_members;
pub mod recursion;
pub mod restricted;
pub mod scoped;
pub mod sequence;
pub mod smells;
pub mod statements;
pub mod swallowed_error;
pub mod switch_default;
mod type_text;
mod union_types;
pub mod pattern_keys;
pub mod documented;
pub mod typescript_members;
pub mod vue;
pub mod written;
pub mod style;
pub mod symbols;

/// The nodes that the typed checks of expressions ask facts about. Each set of kinds and nodes is
/// answered by a run of its own over the unit, so the checks ask about the same nodes and share it.
pub(crate) const TYPED_NODES: [&str; 3] =
    ["singleExpression", "expressionSequence", "templateStringAtom"];

#[cfg(test)]
mod tests {
    use super::TYPED_NODES;
    use super::flow::{ArrayCallbackOptions, NodeArrayCallbackReturnCheck};
    use super::lint::{Typed, TypedFind};
    use super::switch_default::SwitchDefaultCheck;
    use super::symbols::array_sort::ArraySortCompareCheck;
    use super::symbols::catch_variable::UnknownCatchVariableCheck;
    use super::symbols::new_cap::NewCapCheck;
    use std::collections::BTreeSet;
    use ward_analysis_api::domain::ir::SyntaxNode;
    use ward_analysis_api::domain::types::UnitTypeFacts;
    use ward_analysis_engine::domain::check::RuleCheck;
    use ward_analysis_engine::domain::rule::RuleMatch;

    struct NothingFound;

    impl TypedFind for NothingFound {
        fn find(&self, _root: &SyntaxNode, _types: &UnitTypeFacts) -> Vec<RuleMatch> {
            Vec::new()
        }
    }

    #[test]
    fn typed_checks_of_expressions_ask_about_the_same_nodes() {
        let message = String::new;
        let catch = UnknownCatchVariableCheck::new(message()).expect("the shapes parse");
        let options = ArrayCallbackOptions::default();
        let checks: [Box<dyn RuleCheck>; 6] = [
            Box::new(Typed::new(NothingFound)),
            Box::new(NodeArrayCallbackReturnCheck::new(options, message())),
            Box::new(catch),
            Box::new(NewCapCheck(message())),
            Box::new(ArraySortCompareCheck(message())),
            Box::new(SwitchDefaultCheck::typed(message())),
        ];
        let typed: BTreeSet<String> = TYPED_NODES.iter().map(|kind| (*kind).to_owned()).collect();
        for check in checks {
            assert_eq!(check.needs().node_kinds, typed);
        }
    }
}
