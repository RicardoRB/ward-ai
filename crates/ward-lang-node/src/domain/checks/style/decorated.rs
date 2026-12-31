//! The declarative check of nodes in a decorated class, such as an Angular component with
//! `@Component(...)`.

use std::collections::{BTreeMap, BTreeSet};
use ward_analysis_api::domain::ir::{SourceUnit, SyntaxNode};
use ward_analysis_engine::domain::check::{RuleCheck, Visit, leaves, text, visits};
use ward_analysis_engine::domain::regex::JavaRegex;
use ward_analysis_engine::domain::rule::RuleMatch;

const CLASS: &str = "classDeclaration";
const CLASS_ELEMENT: &str = "classElement";
const MEMBER: &str = "propertyMemberDeclaration";
const DECORATOR_LIST: &str = "decoratorList";
const DECORATOR: &str = "decorator";

/// The conditions on the enclosing class.
#[derive(Debug, Clone, Default)]
pub struct ClassCondition {
    /// A pattern a class decorator must match, if present.
    pub decorator: Option<JavaRegex>,
    /// Pairs of a class decorator pattern and a node text pattern; the node must match one pair,
    /// if any pair is given.
    pub entries: Vec<(JavaRegex, JavaRegex)>,
    /// The interface name the class must not implement, if present.
    pub implements_not: Option<String>,
}

/// The conditions on the class member that holds the node.
#[derive(Debug, Clone, Default)]
pub struct MemberCondition {
    /// A pattern a decorator of the member must match, if present.
    pub decorator: Option<JavaRegex>,
    /// Kinds of which the member must have a direct child, if not empty.
    pub has: BTreeSet<String>,
    /// A pattern the member's text must not match, if present.
    pub not_text: Option<JavaRegex>,
}

/// The conditions on the node's own text and on what the node contains.
#[derive(Debug, Clone, Default)]
pub struct NodeCondition {
    /// A pattern the node's text must match, if present.
    pub text: Option<JavaRegex>,
    /// A pattern whose matches are never reported, if present.
    pub exempt: Option<JavaRegex>,
    /// Whether the node must sit inside a decorator of its class.
    pub in_class_decorator: bool,
    /// A pattern no enclosing node's text may match, if present.
    pub not_inside_text: Option<JavaRegex>,
    /// Whether a list of member names is allowed when the class extends another and declares none
    /// of them, so each is an inherited one.
    pub inherited_allowed: bool,
}

/// The conditions on the place of the node in the tree.
#[derive(Debug, Clone, Default)]
pub struct ScopeCondition {
    /// Kinds of which some ancestor must be, if not empty.
    pub inside: BTreeSet<String>,
    /// Kinds of which the parent must be, if not empty.
    pub parent: BTreeSet<String>,
    /// Kinds of which the node must have no direct child.
    pub not_child: BTreeSet<String>,
}

/// The conditions on the name the node carries.
#[derive(Debug, Clone, Default)]
pub struct NameCondition {
    /// For a node whose text is a key, the interface its class must lack for it to be reported.
    pub heritage_missing: BTreeMap<String, String>,
    /// A pattern whose first group is the alias of the node, if present.
    pub alias: Option<JavaRegex>,
    /// Aliases that are never reported.
    pub allowed: BTreeSet<String>,
    /// Whether an `aria-*` alias is allowed when it names the member in camel case.
    pub aria: bool,
}

/// All the conditions of a decorated-class check.
#[derive(Debug, Clone, Default)]
pub struct DecoratedFilters {
    /// The conditions on the enclosing class.
    pub enclosing: ClassCondition,
    /// The conditions on the class member.
    pub member: MemberCondition,
    /// The conditions on the node's text.
    pub node: NodeCondition,
    /// The conditions on the node's place.
    pub scope: ScopeCondition,
    /// The conditions on the node's name.
    pub name: NameCondition,
}

/// Reports the nodes of the given kinds that sit in a decorated class and meet every condition
/// that is set.
#[derive(Debug, Clone)]
pub struct DecoratedClassCheck {
    kinds: BTreeSet<String>,
    filters: DecoratedFilters,
    message: String,
}

/// A node under check with its nearest enclosing class, class element and class member.
struct Site<'t> {
    node: &'t SyntaxNode,
    text: String,
    ancestors: &'t [&'t SyntaxNode],
    class: Option<&'t SyntaxNode>,
    element: Option<&'t SyntaxNode>,
    member: Option<&'t SyntaxNode>,
}

impl<'t> Site<'t> {
    fn of(visit: &'t Visit<'t>) -> Self {
        let ancestors = visit.ancestors.as_slice();
        let nearest = |kind: &str| {
            ancestors
                .iter()
                .rev()
                .copied()
                .find(|node| node.kind == kind)
        };
        let member = if visit.node.kind == MEMBER {
            Some(visit.node)
        } else {
            nearest(MEMBER)
        };
        Self {
            node: visit.node,
            text: text(visit.node),
            ancestors,
            class: nearest(CLASS),
            element: nearest(CLASS_ELEMENT),
            member,
        }
    }

    /// The name of the member that holds the node, or empty when it has none.
    fn member_name(&self) -> String {
        self.element
            .and_then(|element| element.children.iter().find(|child| child.kind == MEMBER))
            .and_then(|member| {
                member
                    .children
                    .iter()
                    .find(|child| child.kind == "propertyName")
            })
            .map(text)
            .unwrap_or_default()
    }
}

/// Whether a decorator directly on `owner` matches the pattern.
fn any_decorator(owner: Option<&SyntaxNode>, pattern: &JavaRegex) -> bool {
    owner.is_some_and(|owner| {
        owner
            .children
            .iter()
            .filter(|child| child.kind == DECORATOR_LIST)
            .flat_map(|list| list.children.iter())
            .filter(|child| child.kind == DECORATOR)
            .any(|decorator| pattern.is_match(&text(decorator)))
    })
}

/// Whether `node` has a direct child of one of the kinds.
fn has_child_of(node: Option<&SyntaxNode>, kinds: &BTreeSet<String>) -> bool {
    node.is_some_and(|node| {
        node.children
            .iter()
            .any(|child| kinds.contains(child.kind.as_str()))
    })
}

/// Whether the heritage of the class names the interface as an identifier.
fn implements_name(class: Option<&SyntaxNode>, name: &str) -> bool {
    class.is_some_and(|class| {
        class
            .children
            .iter()
            .filter(|child| child.kind == "classHeritage")
            .flat_map(leaves)
            .any(|leaf| {
                leaf.kind == "Identifier" && leaf.fields.get("text").is_some_and(|t| t == name)
            })
    })
}

/// Whether `class` extends another and every string of `list`, a member name before an optional
/// `:`, names a member the class does not declare itself.
fn names_inherited_only(class: Option<&SyntaxNode>, list: &SyntaxNode) -> bool {
    let Some(class) = class.filter(|class| extends(class)) else { return false };
    let own: BTreeSet<String> = visits(class, &|kind| kind == "propertyName" || kind == "formalParameterArg")
        .into_iter()
        .filter_map(|visit| {
            let name = visit.node.children.iter().find(|child| child.kind == "assignable");
            if visit.node.kind == "propertyName" { Some(text(visit.node)) } else { name.map(text) }
        })
        .collect();
    let listed: Vec<String> = leaves(list)
        .into_iter()
        .filter(|leaf| leaf.kind == "StringLiteral")
        .map(|leaf| text(leaf).trim_matches(['\'', '"']).split(':').next().unwrap_or_default().trim().to_owned())
        .collect();
    !listed.is_empty() && listed.iter().all(|name| !own.contains(name))
}

fn extends(class: &SyntaxNode) -> bool {
    class
        .children
        .iter()
        .filter(|child| child.kind == "classHeritage")
        .any(|heritage| heritage.children.iter().any(|child| child.kind == "classExtendsClause"))
}

/// Whether the ancestors place the node inside a decorator of its class.
fn in_class_decorator(ancestors: &[&SyntaxNode]) -> bool {
    (2..ancestors.len()).any(|index| {
        ancestors[index].kind == DECORATOR
            && ancestors[index - 1].kind == DECORATOR_LIST
            && ancestors[index - 2].kind == CLASS
    })
}

/// A kebab-case name in camel case, so `aria-label` becomes `ariaLabel`.
fn camel_case(kebab: &str) -> String {
    let mut out = String::new();
    for part in kebab.split('-') {
        if out.is_empty() {
            out.push_str(part);
        } else {
            let mut chars = part.chars();
            if let Some(first) = chars.next() {
                out.extend(first.to_uppercase());
                out.push_str(chars.as_str());
            }
        }
    }
    out
}

fn found_or(pattern: Option<&JavaRegex>, text: &str, absent: bool) -> bool {
    pattern.map_or(absent, |pattern| pattern.is_match(text))
}

impl DecoratedFilters {
    fn holds(&self, site: &Site<'_>) -> bool {
        self.enclosing_ok(site)
            && self.member_ok(site)
            && self.node_ok(site)
            && self.scope_ok(site)
            && self.name_ok(site)
    }

    fn enclosing_ok(&self, site: &Site<'_>) -> bool {
        let condition = &self.enclosing;
        let decorated = condition
            .decorator
            .as_ref()
            .is_none_or(|pattern| any_decorator(site.class, pattern));
        let entry_ok = condition.entries.is_empty()
            || condition.entries.iter().any(|(decorator, text)| {
                any_decorator(site.class, decorator) && text.is_match(&site.text)
            });
        let not_implementing = condition
            .implements_not
            .as_ref()
            .is_none_or(|name| !implements_name(site.class, name));
        decorated && entry_ok && not_implementing
    }

    fn member_ok(&self, site: &Site<'_>) -> bool {
        let condition = &self.member;
        let decorated = condition
            .decorator
            .as_ref()
            .is_none_or(|pattern| any_decorator(site.element, pattern));
        let has = condition.has.is_empty() || has_child_of(site.member, &condition.has);
        let not_text = condition.not_text.as_ref().is_none_or(|pattern| {
            site.member
                .is_none_or(|member| !pattern.is_match(&text(member)))
        });
        decorated && has && not_text
    }

    fn node_ok(&self, site: &Site<'_>) -> bool {
        let condition = &self.node;
        let matched = found_or(condition.text.as_ref(), &site.text, true);
        let exempt = condition
            .exempt
            .as_ref()
            .is_some_and(|p| p.is_match(&site.text));
        let placed = !condition.in_class_decorator || in_class_decorator(site.ancestors);
        let outside = condition.not_inside_text.as_ref().is_none_or(|pattern| {
            site.ancestors
                .iter()
                .all(|ancestor| !pattern.is_match(&text(ancestor)))
        });
        let inherited = condition.inherited_allowed && names_inherited_only(site.class, site.node);
        matched && !exempt && placed && outside && !inherited
    }

    fn scope_ok(&self, site: &Site<'_>) -> bool {
        let condition = &self.scope;
        let inside = condition.inside.is_empty()
            || site
                .ancestors
                .iter()
                .any(|ancestor| condition.inside.contains(ancestor.kind.as_str()));
        let parent = condition.parent.is_empty()
            || site
                .ancestors
                .last()
                .is_some_and(|parent| condition.parent.contains(parent.kind.as_str()));
        let no_child =
            condition.not_child.is_empty() || !has_child_of(Some(site.node), &condition.not_child);
        inside && parent && no_child
    }

    fn name_ok(&self, site: &Site<'_>) -> bool {
        let condition = &self.name;
        let heritage = condition.heritage_missing.is_empty()
            || condition
                .heritage_missing
                .get(&site.text)
                .is_some_and(|name| !implements_name(site.class, name));
        heritage
            && condition
                .alias
                .as_ref()
                .is_none_or(|alias| Self::alias_reported(alias, site, condition))
    }

    fn alias_reported(alias: &JavaRegex, site: &Site<'_>, condition: &NameCondition) -> bool {
        let Some(found) = alias.captures(&site.text) else {
            return false;
        };
        let alias = found.text(1);
        !condition.allowed.contains(alias)
            && !(condition.aria
                && alias.starts_with("aria-")
                && camel_case(alias) == site.member_name())
    }
}

impl DecoratedClassCheck {
    /// The check of the nodes of `kinds` that meet `filters`.
    #[must_use]
    pub const fn new(kinds: BTreeSet<String>, filters: DecoratedFilters, message: String) -> Self {
        Self {
            kinds,
            filters,
            message,
        }
    }
}

impl RuleCheck for DecoratedClassCheck {
    fn matches(&self, root: &SyntaxNode, _unit: &SourceUnit) -> Vec<RuleMatch> {
        let found = visits(root, &|kind| self.kinds.contains(kind));
        found
            .iter()
            .filter(|visit| self.filters.holds(&Site::of(visit)))
            .map(|visit| RuleMatch::at(visit.node.span, self.message.clone()))
            .collect()
    }
}
