//! Reports a component whose destructured props parameter holds more props than a limit, at the
//! object pattern. A rest element (`...rest`) is not a prop of its own and is not counted; a props
//! parameter that is not destructured is not read, as the check cannot see which props its type
//! holds.

use super::react::{components, props_pattern};
use super::stability::react_imports;
use ward_analysis_api::domain::ir::{SourceUnit, SyntaxNode};
use ward_analysis_engine::domain::check::RuleCheck;
use ward_analysis_engine::domain::rule::RuleMatch;

/// The check; the message carries `{value}`, the number of props, and `{max}` the limit.
#[derive(Debug, Clone)]
pub struct ComponentPropsCheck {
    max: usize,
    message: String,
}

impl ComponentPropsCheck {
    /// The check with its limit and message.
    #[must_use]
    pub const fn new(max: usize, message: String) -> Self {
        Self { max, message }
    }
}

fn counted(pattern: &SyntaxNode) -> usize {
    pattern.children.iter().filter(|child| child.kind == "propertyAssignment" && child.children.first().is_none_or(|first| first.kind != "'...'")).count()
}

impl RuleCheck for ComponentPropsCheck {
    fn matches(&self, root: &SyntaxNode, _unit: &SourceUnit) -> Vec<RuleMatch> {
        let imports = react_imports(root);
        components(root, &imports)
            .into_iter()
            .filter_map(props_pattern)
            .filter(|pattern| counted(pattern) > self.max)
            .map(|pattern| RuleMatch::at(pattern.span, self.message.replace("{value}", &counted(pattern).to_string()).replace("{max}", &self.max.to_string())))
            .collect()
    }
}
