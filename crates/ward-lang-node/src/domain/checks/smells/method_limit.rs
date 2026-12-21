//! The check of a class that declares more methods than a limit allows.

use super::tree::{child, children_of, statements, words};
use ward_analysis_api::domain::ir::{SourceUnit, SyntaxNode};
use ward_analysis_engine::domain::check::{RuleCheck, visits};
use ward_analysis_engine::domain::rule::RuleMatch;

const ACCESSOR_PREFIXES: [&str; 3] = ["get", "set", "is"];

/// Reports a class with more than `max` methods that are not accessors. A method counts when it
/// has a body: overload signatures and abstract methods do not. The constructor, the `get` and
/// `set` accessors, and a method named `getX`, `setX` or `isX` whose body holds at most one
/// statement do not count. The methods of a nested class or an object literal belong to those.
#[derive(Debug, Clone)]
pub struct MethodLimitCheck {
    max: usize,
    message: String,
}

impl MethodLimitCheck {
    /// The check; `{value}` and `{max}` of the message are the count and the limit.
    #[must_use]
    pub const fn new(max: usize, message: String) -> Self {
        Self { max, message }
    }
}

/// The name of a method, empty when it has none. TypeScript names a method with `propertyName`
/// or `privateIdentifier`, JavaScript with `classElementName`.
fn method_name(member: &SyntaxNode) -> String {
    let name = ["propertyName", "privateIdentifier", "classElementName"].iter().find_map(|kind| child(member, kind));
    name.map_or_else(String::new, |node| words(node).concat())
}

/// Whether the class element is a method with a body that is not an accessor or the constructor.
fn counts(element: &SyntaxNode) -> bool {
    let Some(member) = child(element, "propertyMemberDeclaration").or_else(|| child(element, "methodDefinition")) else {
        return false;
    };
    let keyword_accessor = child(member, "getter").is_some() || child(member, "setter").is_some();
    child(member, "functionBody").is_some() && !keyword_accessor && method_name(member) != "constructor" && !is_simple_accessor(member)
}

fn is_simple_accessor(member: &SyntaxNode) -> bool {
    let name = method_name(member);
    let named = ACCESSOR_PREFIXES.iter().any(|prefix| name.starts_with(prefix));
    named && child(member, "functionBody").is_some_and(|body| statements(body).len() <= 1)
}

impl RuleCheck for MethodLimitCheck {
    fn matches(&self, root: &SyntaxNode, _unit: &SourceUnit) -> Vec<RuleMatch> {
        visits(root, &|kind| kind == "classTail")
            .into_iter()
            .filter_map(|visit| {
                let count = children_of(visit.node, "classElement").filter(|element| counts(element)).count();
                let class = visit.parent()?;
                (count > self.max).then(|| {
                    let message = self.message.replace("{value}", &count.to_string()).replace("{max}", &self.max.to_string());
                    RuleMatch::at(class.span, message)
                })
            })
            .collect()
    }
}
