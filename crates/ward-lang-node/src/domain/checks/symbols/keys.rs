//! Reports a JSX `key` built from a value that differs on every render: `Math.random()`,
//! `Date.now()` or `crypto.randomUUID()`, alone or inside a template literal, a concatenation or
//! another call. A call inside a function in the attribute (a `useMemo` callback) is not read.

use super::react::{call_parts, walk_shallow};
use super::tree::dotted_name;
use ward_analysis_api::domain::ir::{SourceUnit, SyntaxNode};
use ward_analysis_engine::domain::check::{RuleCheck, text, visits};
use ward_analysis_engine::domain::rule::RuleMatch;

const FRESH_VALUES: [&str; 6] = ["Math.random", "Date.now", "crypto.randomUUID", "window.crypto.randomUUID", "globalThis.crypto.randomUUID", "self.crypto.randomUUID"];

/// Reports the `key` attribute. The message carries `{value}`, the call that makes it change.
#[derive(Debug, Clone)]
pub struct RandomKeyCheck(pub String);

impl RuleCheck for RandomKeyCheck {
    fn matches(&self, root: &SyntaxNode, _unit: &SourceUnit) -> Vec<RuleMatch> {
        visits(root, &|kind| kind == "jsxAttribute")
            .into_iter()
            .filter_map(|visit| {
                let attribute = visit.node;
                let name = attribute.children.first().filter(|name| name.kind == "JsxIdentifier" && text(name) == "key")?;
                let value = attribute.children.iter().find(|child| child.kind == "jsxAttributeValue")?;
                let call = fresh_call(value)?;
                Some(RuleMatch::at(name.span, self.0.replace("{value}", &format!("{call}()"))))
            })
            .collect()
    }
}

fn fresh_call(value: &SyntaxNode) -> Option<String> {
    let mut found = None;
    walk_shallow(&[value], &mut |node, _| {
        if found.is_none()
            && let Some((callee, _)) = call_parts(node)
            && let Some(name) = dotted_name(callee).filter(|name| FRESH_VALUES.contains(&name.as_str()))
        {
            found = Some(name);
        }
    });
    found
}
