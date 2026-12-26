//! The checks that read the element roles and the interactions they allow.
use super::elements::{self, TabIndexReading};
use super::jsx;
use super::roles::TableCheck;
use ward_analysis_api::domain::ir::{SourceUnit, SyntaxNode};
use ward_analysis_engine::domain::check::{RuleCheck, text};
use ward_analysis_engine::domain::rule::RuleMatch;

const ROLE: &str = "role";
const TABINDEX: &str = "tabIndex";
const PRESENTATION: [&str; 2] = ["presentation", "none"];

/// One match at each element that `reported` selects, or at the node it returns.
fn report<'t>(
    check: &TableCheck,
    root: &'t SyntaxNode,
    reported: impl Fn(&'t SyntaxNode) -> Option<&'t SyntaxNode>,
) -> Vec<RuleMatch> {
    check.all(
        jsx::tag_nodes(root)
            .into_iter()
            .filter_map(reported)
            .collect(),
    )
}

/// The static role attribute of an element: present, with a string value.
fn static_role<'t>(element: &'t SyntaxNode, source: &str) -> Option<&'t SyntaxNode> {
    jsx::attribute_named(element, ROLE).filter(|role| jsx::raw_literal(role, source).is_some())
}

fn whole_digits(text: &str) -> bool {
    !text.is_empty() && text.bytes().all(|byte| byte.is_ascii_digit())
}

/// Reports a non-negative tabIndex on a non-interactive element without an interactive role, at
/// the tabIndex attribute.
#[derive(Debug, Clone)]
pub struct NoninteractiveTabindexCheck(pub TableCheck);

impl NoninteractiveTabindexCheck {
    fn reported<'t>(&self, element: &'t SyntaxNode, source: &str) -> Option<&'t SyntaxNode> {
        if !elements::element_not_interactive(self.0.table(), element) {
            return None;
        }
        let tab_index = jsx::attribute_named(element, TABINDEX)
            .filter(|attribute| non_negative(attribute, source))?;
        let Some(role) = jsx::attribute_named(element, ROLE) else {
            return Some(tab_index);
        };
        jsx::raw_literal(role, source)?;
        let interactive = self.0.table().interactive_role(&jsx::tokens(role, source));
        (!interactive).then_some(tab_index)
    }
}

fn non_negative(tab_index: &SyntaxNode, source: &str) -> bool {
    let literal = jsx::raw_literal(tab_index, source).is_some_and(|raw| {
        let trimmed = jsx::java_trim(&raw);
        whole_digits(trimmed.strip_prefix('+').unwrap_or(trimmed)) && trimmed.parse::<i32>().is_ok()
    });
    let braced = jsx::value(tab_index).map(text).is_some_and(|written| {
        written
            .strip_prefix('{')
            .and_then(|rest| rest.strip_suffix('}'))
            .is_some_and(whole_digits)
    });
    literal || braced
}

impl RuleCheck for NoninteractiveTabindexCheck {
    fn matches(&self, root: &SyntaxNode, unit: &SourceUnit) -> Vec<RuleMatch> {
        report(&self.0, root, |element| self.reported(element, unit.text()))
    }
}

/// Reports an interactive role on a non-interactive element, at the role attribute.
#[derive(Debug, Clone)]
pub struct NoninteractiveToInteractiveRoleCheck(pub TableCheck);

impl NoninteractiveToInteractiveRoleCheck {
    fn reported<'t>(&self, element: &'t SyntaxNode, source: &str) -> Option<&'t SyntaxNode> {
        let name = jsx::element_name(element);
        let role = jsx::attribute_named(element, ROLE)?;
        let value = jsx::raw_literal(role, source)?;
        if name == "li" && value == "treeitem" {
            return None;
        }
        let table = self.0.table();
        let reported = elements::is_not_interactive(table, &name, &elements::facts(element))
            && table.interactive_role(&jsx::tokens(role, source))
            && name != "div"
            && name != "span";
        reported.then_some(role)
    }
}

impl RuleCheck for NoninteractiveToInteractiveRoleCheck {
    fn matches(&self, root: &SyntaxNode, unit: &SourceUnit) -> Vec<RuleMatch> {
        report(&self.0, root, |element| self.reported(element, unit.text()))
    }
}

/// Reports a non-interactive role on an interactive element, at the element.
#[derive(Debug, Clone)]
pub struct InteractiveToNoninteractiveRoleCheck(pub TableCheck);

impl InteractiveToNoninteractiveRoleCheck {
    fn reported(&self, element: &SyntaxNode, source: &str) -> bool {
        let Some(role) = jsx::attribute_named(element, ROLE) else {
            return false;
        };
        let Some(value) = jsx::raw_literal(role, source) else {
            return false;
        };
        !elements::custom_element(element)
            && !self.exempt(element, &value)
            && self
                .0
                .table()
                .non_interactive_role(&jsx::tokens(role, source))
    }

    fn exempt(&self, element: &SyntaxNode, value: &str) -> bool {
        let name = jsx::element_name(element);
        let name = name.as_str();
        name == "hr" && PRESENTATION.contains(&value)
            || elements::is_not_interactive(self.0.table(), name, &elements::facts(element))
            || ["div", "span", "source"].contains(&name)
            || (name == "svg" || name == "canvas") && value == "img"
            || name == "a" && !jsx::has_attribute(element, "href")
    }
}

impl RuleCheck for InteractiveToNoninteractiveRoleCheck {
    fn matches(&self, root: &SyntaxNode, unit: &SourceUnit) -> Vec<RuleMatch> {
        report(&self.0, root, |element| {
            self.reported(element, unit.text()).then_some(element)
        })
    }
}

/// Reports an event handler on a non-interactive element, at the element.
#[derive(Debug, Clone)]
pub struct NoninteractiveElementInteractionsCheck(pub TableCheck);

impl NoninteractiveElementInteractionsCheck {
    const TYPES: [&str; 4] = ["focus", "image", "keyboard", "mouse"];
    /// The groups of an element whose load and error events are no interaction.
    const RESOURCE_TYPES: [&str; 3] = ["focus", "keyboard", "mouse"];
    const RESOURCE_ELEMENTS: [&str; 3] = ["img", "iframe", "body"];

    fn handler_groups(element: &SyntaxNode) -> &'static [&'static str] {
        if Self::RESOURCE_ELEMENTS.contains(&jsx::element_name(element).as_str()) {
            &Self::RESOURCE_TYPES
        } else {
            &Self::TYPES
        }
    }

    fn reported(&self, element: &SyntaxNode, source: &str) -> bool {
        let table = self.0.table();
        let silenced = elements::component(element)
            || !elements::has_event_handler(table, Self::handler_groups(element), element)
            || elements::content_editable(element)
            || presentation_role(element, source)
            || elements::hidden(element)
            || self.interactive_role(element, source)
            || self.dialog(element);
        !silenced && elements::element_not_interactive(table, element)
    }

    fn interactive_role(&self, element: &SyntaxNode, source: &str) -> bool {
        let table = self.0.table();
        elements::role_of(table, element, source)
            .and_then(|role| table.role(&role).map(|row| row.interactive))
            .unwrap_or(false)
    }

    fn dialog(&self, element: &SyntaxNode) -> bool {
        self.0
            .table()
            .implicit_role(&jsx::element_name(element), &elements::facts(element))
            == Some("dialog")
    }
}

fn presentation_role(element: &SyntaxNode, source: &str) -> bool {
    jsx::attribute_named(element, ROLE)
        .and_then(|role| jsx::raw_literal(role, source))
        .is_some_and(|value| PRESENTATION.contains(&value.as_str()))
}

impl RuleCheck for NoninteractiveElementInteractionsCheck {
    fn matches(&self, root: &SyntaxNode, unit: &SourceUnit) -> Vec<RuleMatch> {
        report(&self.0, root, |element| {
            self.reported(element, unit.text()).then_some(element)
        })
    }
}

/// Reports an event handler on a static element, at the element.
#[derive(Debug, Clone)]
pub struct StaticElementInteractionsCheck(pub TableCheck);

impl StaticElementInteractionsCheck {
    const TYPES: [&str; 3] = ["focus", "keyboard", "mouse"];

    fn reported(&self, element: &SyntaxNode, source: &str) -> bool {
        let table = self.0.table();
        !elements::component(element)
            && !elements::custom_element(element)
            && !elements::hidden(element)
            && elements::static_element(table, element, source)
            && elements::has_event_handler(table, &Self::TYPES, element)
    }
}

impl RuleCheck for StaticElementInteractionsCheck {
    fn matches(&self, root: &SyntaxNode, unit: &SourceUnit) -> Vec<RuleMatch> {
        report(&self.0, root, |element| {
            self.reported(element, unit.text()).then_some(element)
        })
    }
}

/// Reports a DOM element with a static truthy aria-hidden that can take the focus, at the
/// element.
#[derive(Debug, Clone)]
pub struct AriaHiddenOnFocusableCheck(pub TableCheck);

impl AriaHiddenOnFocusableCheck {
    fn reported(&self, element: &SyntaxNode, source: &str) -> bool {
        if !jsx::is_dom_element(element) || !hidden_with_static_value(element, source) {
            return false;
        }
        let reading = jsx::attribute_named(element, TABINDEX)
            .map_or(TabIndexReading::Unreadable, |attribute| {
                TabIndexReading::of(attribute, source)
            });
        reading == TabIndexReading::NonNegative
            || reading != TabIndexReading::Blocked
            && !elements::element_not_interactive(self.0.table(), element)
    }
}

fn hidden_with_static_value(element: &SyntaxNode, source: &str) -> bool {
    jsx::attribute_named(element, "aria-hidden")
        .and_then(jsx::value)
        .and_then(|value| unwrap_static(jsx::raw(value, source)))
        .is_some_and(|text| text != "false")
}

fn unwrap_static(raw: &str) -> Option<&str> {
    let inner = jsx::braced(raw).unwrap_or(raw);
    if jsx::is_quoted(inner) {
        return Some(jsx::unquoted(inner));
    }
    matches!(inner, "true" | "false").then_some(inner)
}

impl RuleCheck for AriaHiddenOnFocusableCheck {
    fn matches(&self, root: &SyntaxNode, unit: &SourceUnit) -> Vec<RuleMatch> {
        report(&self.0, root, |element| {
            self.reported(element, unit.text()).then_some(element)
        })
    }
}

/// Reports a non-interactive DOM element with an interactive static role and no tabIndex, at the
/// element.
#[derive(Debug, Clone)]
pub struct UseFocusableInteractiveCheck(pub TableCheck);

impl UseFocusableInteractiveCheck {
    fn reported(&self, element: &SyntaxNode, source: &str) -> bool {
        let table = self.0.table();
        jsx::is_dom_element(element)
            && elements::element_not_interactive(table, element)
            && !jsx::has_attribute(element, TABINDEX)
            && static_role(element, source)
                .is_some_and(|role| table.interactive_role(&jsx::tokens(role, source)))
    }
}

impl RuleCheck for UseFocusableInteractiveCheck {
    fn matches(&self, root: &SyntaxNode, unit: &SourceUnit) -> Vec<RuleMatch> {
        report(&self.0, root, |element| {
            self.reported(element, unit.text()).then_some(element)
        })
    }
}

/// Reports an explicit role that equals the element's implicit role, at the role value.
#[derive(Debug, Clone)]
pub struct NoRedundantRolesCheck(pub TableCheck);

impl NoRedundantRolesCheck {
    fn redundant<'t>(&self, element: &'t SyntaxNode, source: &str) -> Option<&'t SyntaxNode> {
        let table = self.0.table();
        let implicit =
            table.implicit_role(&jsx::element_name(element), &elements::facts(element))?;
        let role = jsx::attribute_named(element, ROLE)?;
        let tokens = jsx::tokens(role, source);
        let explicit = table.first_concrete(&tokens)?;
        if explicit == implicit {
            jsx::value(role)
        } else {
            None
        }
    }
}

impl RuleCheck for NoRedundantRolesCheck {
    fn matches(&self, root: &SyntaxNode, unit: &SourceUnit) -> Vec<RuleMatch> {
        report(&self.0, root, |element| {
            self.redundant(element, unit.text())
        })
    }
}

/// Reports a static role that a semantic HTML element would give, at the role attribute.
#[derive(Debug, Clone)]
pub struct SemanticElementCheck(pub TableCheck);

impl SemanticElementCheck {
    const EXCLUDED_ROLES: [&str; 6] = ["img", "combobox", "listbox", "option", "status", "alert"];

    fn reported<'t>(&self, element: &'t SyntaxNode, source: &str) -> Option<&'t SyntaxNode> {
        if elements::component(element) || elements::custom_element(element) {
            return None;
        }
        let role = jsx::attribute_named(element, ROLE)?;
        let value = jsx::raw_literal(role, source)?;
        // no element means "presentation": the role takes the meaning of its element away
        if Self::EXCLUDED_ROLES.contains(&value.as_str()) || PRESENTATION.contains(&value.as_str()) {
            return None;
        }
        let tokens = jsx::tokens(role, source);
        let name = self.0.table().first_concrete(&tokens)?;
        let element_name = jsx::element_name(element);
        let semantic = self
            .0
            .table()
            .semantic_elements(name)
            .iter()
            .any(|concept| {
                concept.element == element_name
                    && concept.attributes.iter().all(|(attribute, wanted)| {
                        attributes_named(element, attribute)
                            .any(|found| jsx::literal(found).as_ref() == Some(wanted))
                    })
            });
        (!semantic).then_some(role)
    }
}

fn attributes_named<'t>(
    element: &'t SyntaxNode,
    wanted: &str,
) -> impl Iterator<Item = &'t SyntaxNode> {
    jsx::attributes(element)
        .into_iter()
        .filter(move |attribute| jsx::name(attribute) == wanted)
}

impl RuleCheck for SemanticElementCheck {
    fn matches(&self, root: &SyntaxNode, unit: &SourceUnit) -> Vec<RuleMatch> {
        report(&self.0, root, |element| self.reported(element, unit.text()))
    }
}

/// Reports an `svg` with an image role and no accessible name, at its opening element.
#[derive(Debug, Clone)]
pub struct SvgTitleCheck(pub TableCheck);

impl SvgTitleCheck {
    const NAME_REQUIRED: [&str; 4] = ["img", "image", "graphics-document", "graphics-symbol"];

    fn reported(&self, element: &SyntaxNode, opening: &SyntaxNode, source: &str) -> bool {
        let silenced = jsx::element_name(opening) != "svg"
            || aria_hidden_silences(opening)
            || valid_title(element)
            || !self.names_required(opening, source)
            || jsx::has_attribute(opening, "aria-label");
        !silenced && !valid_labelled_by(element, opening)
    }

    fn names_required(&self, opening: &SyntaxNode, source: &str) -> bool {
        elements::role_of(self.0.table(), opening, source)
            .is_some_and(|role| Self::NAME_REQUIRED.contains(&role.as_str()))
    }
}

fn is_inner(child: &SyntaxNode) -> bool {
    child.kind != jsx::OPENING && child.kind != jsx::CLOSING
}

fn element_opening(child: &SyntaxNode) -> Option<&SyntaxNode> {
    (child.kind == jsx::ELEMENT)
        .then(|| jsx::child(child, jsx::OPENING))
        .flatten()
}

fn aria_hidden_silences(opening: &SyntaxNode) -> bool {
    attributes_named(opening, "aria-hidden").any(|attribute| {
        jsx::value(attribute).is_none() || jsx::literal(attribute).is_some_and(|v| v == "true")
    })
}

fn valid_title(svg: &SyntaxNode) -> bool {
    let children: Vec<&SyntaxNode> = svg
        .children
        .iter()
        .filter(|child| is_inner(child))
        .collect();
    let Some(title) = children.get(1).copied() else {
        return false;
    };
    element_opening(title).is_some_and(|opening| {
        jsx::element_name(opening) == "title" && title.children.iter().any(is_inner)
    })
}

fn valid_labelled_by(svg: &SyntaxNode, opening: &SyntaxNode) -> bool {
    let Some(labelled_by) = jsx::attribute_named(opening, "aria-labelledby").and_then(jsx::literal)
    else {
        return false;
    };
    svg.children
        .iter()
        .filter_map(element_opening)
        .any(|child| {
            attributes_named(child, "id")
                .any(|attribute| jsx::literal(attribute).as_ref() == Some(&labelled_by))
        })
}

impl RuleCheck for SvgTitleCheck {
    fn matches(&self, root: &SyntaxNode, unit: &SourceUnit) -> Vec<RuleMatch> {
        let elements =
            ward_analysis_engine::domain::check::visits(root, &|kind| kind == jsx::ELEMENT);
        let nodes = elements
            .into_iter()
            .filter_map(|visit| {
                let opening = jsx::child(visit.node, jsx::OPENING)?;
                self.reported(visit.node, opening, unit.text())
                    .then_some(opening)
            })
            .collect();
        self.0.all(nodes)
    }
}
