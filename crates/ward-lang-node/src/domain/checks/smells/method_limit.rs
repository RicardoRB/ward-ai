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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::checks::smells::tree::fixtures::parsed;

    fn counts_of(path: &str, text: &str, max: usize) -> Vec<String> {
        let (unit, tree) = parsed(path, text);
        MethodLimitCheck::new(max, "{value}/{max}".to_owned()).matches(&tree, &unit).into_iter().map(|found| found.message).collect()
    }

    #[test]
    fn a_class_over_the_limit_reports_its_count_and_limit() {
        assert_eq!(counts_of("a.ts", "class A { a() {} b() {} c() {} }", 2), vec!["3/2"]);
    }

    #[test]
    fn a_class_at_the_limit_is_left_alone() {
        assert!(counts_of("a.ts", "class A { a() {} b() {} }", 2).is_empty());
    }

    #[test]
    fn keyword_accessors_the_constructor_and_signatures_do_not_count() {
        let text = "class A { constructor() {} get x() { return 1; } set x(v) {} a(): void; a(n?: number): void {} abstract b(): void; }";
        assert!(counts_of("a.ts", text, 1).is_empty());
    }

    #[test]
    fn a_trivial_getter_by_name_does_not_count_but_a_long_one_does() {
        let text = "class A { getA() { return 1; } isB() { return true; } setC(v) { this.c = v; } getD() { const x = 1; return x; } }";
        assert_eq!(counts_of("a.ts", text, 0), vec!["1/0"]);
    }

    #[test]
    fn a_nested_class_and_an_object_literal_count_for_themselves() {
        let text = "class A { a() {} inner = class { b() {} c() {} }; o = { d() {}, e() {} }; }";
        assert_eq!(counts_of("a.ts", text, 1), vec!["2/1"]);
    }

    #[test]
    fn a_property_holding_an_arrow_function_is_not_a_method() {
        assert!(counts_of("a.ts", "class A { f = () => { return 1; }; g = () => { return 2; }; }", 1).is_empty());
    }

    #[test]
    fn javascript_methods_count_the_same_way() {
        let text = "class A { constructor() {} get x() { return 1; } a() {} b() {} static c() {} #d() {} }";
        assert_eq!(counts_of("a.js", text, 3), vec!["4/3"]);
    }
}
