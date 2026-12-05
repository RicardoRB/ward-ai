//! The checks that read the ARIA role, attribute and value tables of Biome 2.5.15.
use super::elements;
use super::jsx;
use super::table::AriaRoleTable;
use std::sync::Arc;
use ward_analysis_api::domain::ir::{SourceUnit, SyntaxNode};
use ward_analysis_engine::domain::check::RuleCheck;
use ward_analysis_engine::domain::rule::RuleMatch;

const PREFIX: &str = "aria-";
const ROLE: &str = "role";
const TABINDEX: &str = "tabIndex";
const UNSUPPORTED: [&str; 4] = ["meta", "html", "script", "style"];

/// The role table and the message every check of this module carries.
#[derive(Debug, Clone)]
pub struct TableCheck {
    table: Arc<AriaRoleTable>,
    message: String,
}

impl TableCheck {
    /// The table and message of a check.
    #[must_use]
    pub const fn new(table: Arc<AriaRoleTable>, message: String) -> Self {
        Self { table, message }
    }

    /// The role table.
    #[must_use]
    pub fn table(&self) -> &AriaRoleTable {
        &self.table
    }

    /// A match at `node` with the message.
    #[must_use]
    pub fn at(&self, node: &SyntaxNode) -> RuleMatch {
        RuleMatch::at(node.span, self.message.clone())
    }

    /// One match at each of `nodes`.
    #[must_use]
    pub fn all(&self, nodes: Vec<&SyntaxNode>) -> Vec<RuleMatch> {
        nodes.into_iter().map(|node| self.at(node)).collect()
    }
}

fn aria_attributes(element: &SyntaxNode) -> impl Iterator<Item = &SyntaxNode> {
    jsx::attributes(element)
        .into_iter()
        .filter(|attribute| jsx::name(attribute).starts_with(PREFIX))
}

/// Reports each `aria-*` attribute of a DOM element that is not an ARIA attribute of the table,
/// at the element. Components are not checked.
#[derive(Debug, Clone)]
pub struct AriaPropsCheck(pub TableCheck);

impl RuleCheck for AriaPropsCheck {
    fn matches(&self, root: &SyntaxNode, _unit: &SourceUnit) -> Vec<RuleMatch> {
        let table = self.0.table();
        let mut found = Vec::new();
        for element in jsx::tag_nodes(root) {
            if !jsx::is_dom_element(element) {
                continue;
            }
            let unknown = aria_attributes(element)
                .filter(|attribute| table.attribute(&jsx::name(attribute)).is_none())
                .count();
            found.extend((0..unknown).map(|_| self.0.at(element)));
        }
        found
    }
}

/// Reports an element whose static `role` names no concrete role, at the element.
#[derive(Debug, Clone)]
pub struct AriaRoleCheck(pub TableCheck);

impl RuleCheck for AriaRoleCheck {
    fn matches(&self, root: &SyntaxNode, unit: &SourceUnit) -> Vec<RuleMatch> {
        let source = unit.text();
        let invalid = |element: &SyntaxNode| {
            jsx::attribute_named(element, ROLE)
                .filter(|role| jsx::raw_literal(role, source).is_some())
                .is_some_and(|role| {
                    !jsx::tokens(role, source)
                        .iter()
                        .any(|token| self.0.table().is_concrete(token))
                })
        };
        self.0.all(
            jsx::tag_nodes(root)
                .into_iter()
                .filter(|element| invalid(element))
                .collect(),
        )
    }
}

/// Reports a static `aria-*` value that the table rejects for the attribute, at the attribute.
#[derive(Debug, Clone)]
pub struct AriaValuesCheck(pub TableCheck);

impl AriaValuesCheck {
    fn rejected(&self, attribute: &SyntaxNode, source: &str) -> bool {
        self.0
            .table()
            .attribute(&jsx::name(attribute))
            .zip(jsx::raw_literal(attribute, source))
            .is_some_and(|(row, raw)| !elements::valid_value(row, &raw))
    }
}

impl RuleCheck for AriaValuesCheck {
    fn matches(&self, root: &SyntaxNode, unit: &SourceUnit) -> Vec<RuleMatch> {
        let nodes = jsx::tag_nodes(root)
            .into_iter()
            .flat_map(aria_attributes)
            .filter(|attribute| self.rejected(attribute, unit.text()))
            .collect();
        self.0.all(nodes)
    }
}

/// Reports a DOM element whose static role lacks a required attribute, at the role attribute. A
/// separator without tabIndex is exempt.
#[derive(Debug, Clone)]
pub struct AriaPropsForRoleCheck(pub TableCheck);

impl AriaPropsForRoleCheck {
    fn reported<'t>(&self, element: &'t SyntaxNode, source: &str) -> Option<&'t SyntaxNode> {
        if !jsx::is_dom_element(element) {
            return None;
        }
        let role = jsx::attribute_named(element, ROLE)?;
        jsx::raw_literal(role, source)?;
        let tokens = jsx::tokens(role, source);
        let name = self.0.table().first_concrete(&tokens)?;
        if name == "separator" && !jsx::has_attribute(element, TABINDEX) {
            return None;
        }
        let present = elements::facts(element).present;
        let missing = self
            .0
            .table()
            .role(name)
            .is_some_and(|row| row.required.iter().any(|needed| !present.contains(needed)));
        missing.then_some(role)
    }
}

impl RuleCheck for AriaPropsForRoleCheck {
    fn matches(&self, root: &SyntaxNode, unit: &SourceUnit) -> Vec<RuleMatch> {
        let nodes = jsx::tag_nodes(root)
            .into_iter()
            .filter_map(|element| self.reported(element, unit.text()))
            .collect();
        self.0.all(nodes)
    }
}

/// Reports a DOM element with an ARIA attribute its role does not support, or that the role
/// prohibits, at the element. A null or undefined value is skipped, and so is a role-less
/// element's global attribute.
#[derive(Debug, Clone)]
pub struct AriaPropsSupportedByRoleCheck(pub TableCheck);

impl AriaPropsSupportedByRoleCheck {
    fn unsupported(&self, element: &SyntaxNode, source: &str) -> bool {
        let table = self.0.table();
        let role = elements::role_of(table, element, source);
        let row = role.as_deref().and_then(|name| table.role(name));
        let global = table.global_attributes();
        aria_attributes(element)
            .filter(|attribute| table.attribute(&jsx::name(attribute)).is_some())
            .filter(|attribute| !elements::null_value(attribute))
            .map(jsx::name)
            .any(|name| {
                let prohibited = row.is_some_and(|found| found.prohibited.contains(&name));
                let supported = row.is_some_and(|found| found.supported.contains(&name));
                prohibited || !global.contains(&name) && !supported
            })
    }
}

impl RuleCheck for AriaPropsSupportedByRoleCheck {
    fn matches(&self, root: &SyntaxNode, unit: &SourceUnit) -> Vec<RuleMatch> {
        let nodes = jsx::tag_nodes(root)
            .into_iter()
            .filter(|element| jsx::is_dom_element(element))
            .filter(|element| self.unsupported(element, unit.text()))
            .collect();
        self.0.all(nodes)
    }
}

/// Reports a meta, html, script or style element that has a role or a known `aria-*` attribute,
/// at the element.
#[derive(Debug, Clone)]
pub struct AriaUnsupportedElementsCheck(pub TableCheck);

impl AriaUnsupportedElementsCheck {
    fn known_role_or_aria(&self, name: &str) -> bool {
        name == ROLE || name.starts_with(PREFIX) && self.0.table().attribute(name).is_some()
    }
}

impl RuleCheck for AriaUnsupportedElementsCheck {
    fn matches(&self, root: &SyntaxNode, _unit: &SourceUnit) -> Vec<RuleMatch> {
        let nodes = jsx::tag_nodes(root)
            .into_iter()
            .filter(|element| UNSUPPORTED.contains(&jsx::element_name(element).as_str()))
            .filter(|element| {
                jsx::names(element)
                    .iter()
                    .any(|name| self.known_role_or_aria(name))
            })
            .collect();
        self.0.all(nodes)
    }
}

/// Reports a non-interactive DOM element with aria-activedescendant and no tabIndex, at the
/// element.
#[derive(Debug, Clone)]
pub struct ActivedescendantTabindexCheck(pub TableCheck);

impl ActivedescendantTabindexCheck {
    fn reported(&self, element: &SyntaxNode) -> bool {
        let names = jsx::names(element);
        let has = |wanted: &str| names.iter().any(|name| name == wanted);
        jsx::is_dom_element(element)
            && elements::element_not_interactive(self.0.table(), element)
            && has("aria-activedescendant")
            && !has(TABINDEX)
    }
}

impl RuleCheck for ActivedescendantTabindexCheck {
    fn matches(&self, root: &SyntaxNode, _unit: &SourceUnit) -> Vec<RuleMatch> {
        let nodes = jsx::tag_nodes(root)
            .into_iter()
            .filter(|element| self.reported(element))
            .collect();
        self.0.all(nodes)
    }
}
