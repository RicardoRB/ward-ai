//! The JSX checks of attributes and element contents that need no ARIA table: duplicate, missing
//! and paired attributes, attribute values, empty and void elements and captions.
use super::jsx;
use std::collections::BTreeSet;
use ward_analysis_api::domain::ir::{SourceUnit, SyntaxNode};
use ward_analysis_engine::domain::check::{RuleCheck, text, visits};
use ward_analysis_engine::domain::regex::JavaRegex;
use ward_analysis_engine::domain::rule::RuleMatch;

const VALUE_PLACEHOLDER: &str = "{value}";
const MAX_PLACEHOLDER: &str = "{max}";

fn at(node: &SyntaxNode, message: &str) -> RuleMatch {
    RuleMatch::at(node.span, message)
}

pub(super) fn all(nodes: Vec<&SyntaxNode>, message: &str) -> Vec<RuleMatch> {
    nodes.into_iter().map(|node| at(node, message)).collect()
}

/// A match at `node` whose message names the node's text.
pub(super) fn named_at(node: &SyntaxNode, message: &str) -> RuleMatch {
    let filled = message
        .replace(VALUE_PLACEHOLDER, &text(node))
        .replace(MAX_PLACEHOLDER, "");
    RuleMatch::at(node.span, filled)
}

/// An element named as written, optionally with a condition on it: `name` for any element of
/// that name, `name[attribute]` for one that has the attribute, or `name[attribute=value]` for one
/// whose static attribute value is that value.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ElementSpec {
    name: String,
    attribute: String,
    value: String,
}

impl ElementSpec {
    /// Reads a spec written as in the rule file.
    #[must_use]
    pub fn parse(text: &str) -> Self {
        let Some(open) = text.find('[') else {
            return Self::of(text, "", "");
        };
        let condition = text[open + 1..]
            .strip_suffix(']')
            .unwrap_or(&text[open + 1..]);
        match condition.split_once('=') {
            Some((attribute, value)) => Self::of(&text[..open], attribute, value),
            None => Self::of(&text[..open], condition, ""),
        }
    }

    fn of(name: &str, attribute: &str, value: &str) -> Self {
        Self {
            name: name.to_owned(),
            attribute: attribute.to_owned(),
            value: value.to_owned(),
        }
    }

    /// Reads every spec of a list.
    #[must_use]
    pub fn all<'a>(texts: impl IntoIterator<Item = &'a String>) -> Vec<Self> {
        texts.into_iter().map(|text| Self::parse(text)).collect()
    }

    /// Whether the element is named by this spec and meets its condition.
    #[must_use]
    pub fn selects(&self, element: &SyntaxNode) -> bool {
        if self.name != jsx::element_name(element) {
            return false;
        }
        self.attribute.is_empty()
            || jsx::attributes(element)
                .into_iter()
                .filter(|candidate| jsx::name(candidate) == self.attribute)
                .any(|candidate| {
                    self.value.is_empty()
                        || jsx::literal(candidate).is_some_and(|found| found == self.value)
                })
    }
}

fn selected_by(specs: &[ElementSpec], element: &SyntaxNode) -> bool {
    specs.iter().any(|spec| spec.selects(element))
}

/// Reports the first of each attribute an element declares more than once, at that attribute.
#[derive(Debug, Clone)]
pub struct DuplicatePropsCheck(pub String);

impl RuleCheck for DuplicatePropsCheck {
    fn matches(&self, root: &SyntaxNode, _unit: &SourceUnit) -> Vec<RuleMatch> {
        jsx::tag_nodes(root)
            .into_iter()
            .flat_map(duplicates)
            .map(|attribute| named_at(attribute, &self.0))
            .collect()
    }
}

fn duplicates(element: &SyntaxNode) -> Vec<&SyntaxNode> {
    let all = jsx::attributes(element);
    let names: Vec<String> = all.iter().map(|attribute| jsx::name(attribute)).collect();
    let mut reported = BTreeSet::new();
    let mut out = Vec::new();
    for (index, name) in names.iter().enumerate() {
        let first = names
            .iter()
            .position(|other| other == name)
            .unwrap_or(index);
        if first < index && reported.insert(name.clone()) {
            out.push(all[first]);
        }
    }
    out
}

/// Reports a selected element without content, at the element.
#[derive(Debug, Clone)]
pub struct JsxEmptyElementCheck {
    /// The elements the check reads.
    pub elements: Vec<ElementSpec>,
    /// The attributes that exempt an element.
    pub exempt: BTreeSet<String>,
    /// The message of each finding.
    pub message: String,
    /// Whether an element that is the value of a prop, or of a property of an object that is, is
    /// skipped: the component that takes it may give it its content.
    pub skip_props: bool,
}

impl JsxEmptyElementCheck {
    fn reportable(&self, node: &SyntaxNode) -> bool {
        if node.kind == jsx::SELF_CLOSING {
            return self.selected(node);
        }
        jsx::child(node, jsx::OPENING).is_some_and(|opening| self.selected(opening))
            && !node.children.iter().any(has_content)
    }

    fn selected(&self, element: &SyntaxNode) -> bool {
        selected_by(&self.elements, element)
            && !jsx::names(element)
                .iter()
                .any(|name| self.exempt.contains(name))
    }
}

fn has_content(child: &SyntaxNode) -> bool {
    child.kind != jsx::OPENING && child.kind != jsx::CLOSING && !jsx::is_blank(&text(child))
}

impl RuleCheck for JsxEmptyElementCheck {
    fn matches(&self, root: &SyntaxNode, _unit: &SourceUnit) -> Vec<RuleMatch> {
        let nodes = visits(root, &|kind| {
            kind == jsx::ELEMENT || kind == jsx::SELF_CLOSING
        })
        .into_iter()
        .filter(|visit| !(self.skip_props && is_prop_value(outer(visit.node, &visit.ancestors))))
        .map(|visit| visit.node)
        .filter(|node| self.reportable(node))
        .collect();
        all(nodes, &self.message)
    }
}

/// The ancestors of the element of `node`, which is the whole element or its opening tag.
fn outer<'a, 't>(node: &SyntaxNode, ancestors: &'a [&'t SyntaxNode]) -> &'a [&'t SyntaxNode] {
    match ancestors {
        [rest @ .., element] if node.kind == jsx::OPENING && element.kind == jsx::ELEMENT => rest,
        _ => ancestors,
    }
}

/// Whether only braces, parentheses and object properties stand between a node and the prop it
/// is in: an element, a function, an array or an operator there makes the node a part of the value.
fn is_prop_value(ancestors: &[&SyntaxNode]) -> bool {
    let wraps = |index: usize| {
        let node = ancestors[index];
        // the node through which the anchor was reached; none for the anchor's own parent
        let came_from = ancestors.get(index + 1).and_then(|child| node.children.iter().position(|own| std::ptr::eq(own, *child)));
        match node.kind.as_str() {
            "jsxExpressionContainer" | "objectLiteral" | "propertyAssignment" | "arrayLiteral" | "elementList" | "arrayElement" => true,
            "jsxElement" | "expressionSequence" => node.children.len() == 1,
            "singleExpression" => passes_value(node, came_from),
            _ => false,
        }
    };
    (0..ancestors.len()).rev().find(|&index| !wraps(index)).is_some_and(|index| ancestors[index].kind == "jsxAttributeValue")
}

/// Whether the value of the expression `node` can be that of its child at `from`: the only child,
/// what parentheses hold, a branch of a conditional or the right side of `&&`, `||` or `??`.
fn passes_value(node: &SyntaxNode, from: Option<usize>) -> bool {
    let operator = node.children.get(1).map_or("", |token| token.kind.as_str());
    match node.children.len() {
        1 => true,
        _ if node.children.first().is_some_and(|first| first.kind == "'('") => true,
        // `value as Type` and `value!` are the value
        3 if matches!(operator, "'as'" | "'satisfies'") => from == Some(0),
        2 if operator == "'!'" => from == Some(0),
        5 => operator == "'?'" && matches!(from, Some(2 | 4)),
        3 => matches!(operator, "'&&'" | "'||'" | "'??'") && from == Some(2),
        _ => false,
    }
}

/// Reports a void element written with children, at the element.
#[derive(Debug, Clone)]
pub struct VoidElementChildrenCheck {
    /// The void elements.
    pub elements: Vec<ElementSpec>,
    /// The message of each finding.
    pub message: String,
}

impl RuleCheck for VoidElementChildrenCheck {
    fn matches(&self, root: &SyntaxNode, _unit: &SourceUnit) -> Vec<RuleMatch> {
        let nodes = visits(root, &|kind| kind == jsx::ELEMENT)
            .into_iter()
            .map(|visit| visit.node)
            .filter(|element| {
                element
                    .children
                    .iter()
                    .filter(|child| child.kind == jsx::OPENING)
                    .any(|opening| selected_by(&self.elements, opening))
                    && element
                    .children
                    .iter()
                    .any(|child| child.kind != jsx::OPENING && child.kind != jsx::CLOSING)
            })
            .collect();
        all(nodes, &self.message)
    }
}

/// Reports a video or audio without a captions track, at the element.
#[derive(Debug, Clone)]
pub struct MediaCaptionCheck(pub String);

impl RuleCheck for MediaCaptionCheck {
    fn matches(&self, root: &SyntaxNode, _unit: &SourceUnit) -> Vec<RuleMatch> {
        let nodes = visits(root, &|kind| {
            kind == jsx::ELEMENT || kind == jsx::SELF_CLOSING
        })
        .into_iter()
        .map(|visit| visit.node)
        .filter(|node| media_reported(node))
        .collect();
        all(nodes, &self.0)
    }
}

fn media_reported(node: &SyntaxNode) -> bool {
    if node.kind == jsx::SELF_CLOSING {
        return media_without_muted_or_spread(node);
    }
    jsx::child(node, jsx::OPENING).is_some_and(media_without_muted_or_spread)
        && !node.children.iter().any(|child| {
            child.kind != jsx::OPENING && child.kind != jsx::CLOSING && captions_track(child)
        })
}

fn media_without_muted_or_spread(element: &SyntaxNode) -> bool {
    matches!(jsx::element_name(element).as_str(), "video" | "audio")
        && !jsx::has_attribute(element, "muted")
        && !jsx::has_spread(element)
}

fn captions_track(child: &SyntaxNode) -> bool {
    let element = child
        .children
        .iter()
        .find(|inner| jsx::is_tag(&inner.kind))
        .unwrap_or(child);
    jsx::element_name(element) == "track"
        && jsx::attributes(element)
            .into_iter()
            .filter(|attribute| jsx::name(attribute) == "kind")
            .any(|attribute| {
                jsx::literal(attribute).is_some_and(|kind| kind.eq_ignore_ascii_case("captions"))
            })
}

/// Reports an attribute value whose text the pattern finds, at the value or its expression.
#[derive(Debug, Clone)]
pub struct JsxAttributeValueCheck {
    /// The attribute name, or `None` for every attribute.
    pub attribute: Option<String>,
    /// Whether the match is at the expression inside the braces.
    pub at_expression: bool,
    /// The pattern of the value text.
    pub text: JavaRegex,
    /// The message of each finding.
    pub message: String,
}

impl JsxAttributeValueCheck {
    fn named(&self, attribute: &SyntaxNode) -> bool {
        attribute.children.iter().any(|child| {
            child.kind == "JsxIdentifier"
                && self
                    .attribute
                    .as_ref()
                    .is_none_or(|wanted| *wanted == text(child))
        })
    }

    fn reported<'t>(&self, value: &'t SyntaxNode) -> &'t SyntaxNode {
        if !self.at_expression {
            return value;
        }
        value
            .children
            .iter()
            .flat_map(|container| container.children.iter())
            .find(|child| {
                let written = text(child);
                written != "{" && written != "}"
            })
            .unwrap_or(value)
    }
}

impl RuleCheck for JsxAttributeValueCheck {
    fn matches(&self, root: &SyntaxNode, _unit: &SourceUnit) -> Vec<RuleMatch> {
        visits(root, &|kind| kind == jsx::ATTRIBUTE)
            .into_iter()
            .filter(|visit| self.named(visit.node))
            .flat_map(|visit| {
                visit
                    .node
                    .children
                    .iter()
                    .filter(|child| child.kind == "jsxAttributeValue")
            })
            .filter(|value| self.text.is_match(&text(value)))
            .map(|value| {
                let filled = self
                    .message
                    .replace(VALUE_PLACEHOLDER, &text(value))
                    .replace(MAX_PLACEHOLDER, "");
                RuleMatch::at(self.reported(value).span, filled)
            })
            .collect()
    }
}

/// One handler and the handlers of which one must come with it, written `trigger:a|b`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HandlerPair {
    trigger: String,
    partners: BTreeSet<String>,
}

impl HandlerPair {
    /// Reads a pair written as in the rule file; `None` when it has no colon.
    #[must_use]
    pub fn parse(text: &str) -> Option<Self> {
        let (trigger, partners) = text.split_once(':')?;
        Some(Self {
            trigger: trigger.to_owned(),
            partners: partners.split('|').map(str::to_owned).collect(),
        })
    }

    fn unpaired(&self, names: &[String]) -> bool {
        names.contains(&self.trigger)
            && !self.partners.iter().any(|partner| names.contains(partner))
    }
}

/// The properties a spread of written objects gives: of one object, or of those a condition picks
/// from, where a property that any of them gives counts; none when the content is unknown.
fn spread_properties(value: &SyntaxNode) -> Option<Vec<(String, bool)>> {
    if let Some(properties) = jsx::written_properties(value) {
        return Some(properties);
    }
    let branches = match value.children.as_slice() {
        [open, inner, _] if open.kind == "'('" => return spread_properties(picked(inner)),
        [_, question, then, _, other] if question.kind == "'?'" => vec![then, other],
        [_, and, then] if and.kind == "'&&'" => vec![then],
        _ => return None,
    };
    let mut given = Vec::new();
    for branch in branches {
        given.extend(spread_properties(branch)?.into_iter().filter(|(_, null)| !null));
    }
    Some(given)
}

/// The expression inside parentheses.
fn picked(inner: &SyntaxNode) -> &SyntaxNode {
    match inner.children.as_slice() {
        [only] if inner.kind == "expressionSequence" => only,
        _ => inner,
    }
}

/// What the attributes of an element give it, spreads of a written object included.
#[derive(Default)]
struct Given {
    /// The attributes with a value; a handler set to null or undefined is no handler.
    names: Vec<String>,
    /// Whether a spread of unknown content gives something.
    unknown: bool,
    /// The attributes written as null after the last such spread.
    removed: BTreeSet<String>,
}

impl Given {
    fn by(element: &SyntaxNode) -> Self {
        let mut given = Self::default();
        for attribute in jsx::attributes(element) {
            let Some(spread) = jsx::spread_value(attribute) else {
                given.set(jsx::name(attribute), super::elements::null_value(attribute));
                continue;
            };
            match spread_properties(spread) {
                Some(properties) => properties.into_iter().for_each(|(name, null)| given.set(name, null)),
                None => {
                    given.unknown = true;
                    given.removed.clear();
                }
            }
        }
        given
    }

    fn set(&mut self, name: String, null: bool) {
        self.names.retain(|known| *known != name);
        if null {
            self.removed.insert(name);
        } else {
            self.removed.remove(&name);
            self.names.push(name);
        }
    }

    /// Whether a spread of unknown content may give a partner of `pair`.
    fn may_give(&self, pair: &HandlerPair) -> bool {
        self.unknown && pair.partners.iter().any(|partner| !self.removed.contains(partner))
    }
}

/// Reports a DOM element with a handler and none of its partners, at the element.
#[derive(Debug, Clone)]
pub struct JsxHandlerPairCheck {
    /// The pairs.
    pub pairs: Vec<HandlerPair>,
    /// The elements that need no partner.
    pub exempt: Vec<ElementSpec>,
    /// Whether an element with a spread is skipped: it may carry the partner.
    pub silent_on_spread: bool,
    /// Whether an element hidden by `aria-hidden` is skipped.
    pub skip_hidden: bool,
    /// The message of each finding.
    pub message: String,
}

impl RuleCheck for JsxHandlerPairCheck {
    fn matches(&self, root: &SyntaxNode, unit: &SourceUnit) -> Vec<RuleMatch> {
        let nodes = jsx::tag_nodes(root)
            .into_iter()
            .filter(|element| jsx::is_dom_element(element))
            .filter(|element| !selected_by(&self.exempt, element))
            .filter(|element| {
                !(self.skip_hidden && surely_hidden(element, unit.text()))
            })
            .filter(|element| {
                let given = Given::by(element);
                self.pairs.iter().any(|pair| pair.unpaired(&given.names) && !(self.silent_on_spread && given.may_give(pair)))
            })
            .collect();
        all(nodes, &self.message)
    }
}

/// Whether the value of an attribute is written as an empty string.
fn empty_value(attribute: &SyntaxNode) -> bool {
    jsx::value(attribute).is_some_and(|value| {
        let written = text(value);
        let written = written.trim_matches(['{', '}', ' ']);
        ['"', '\'', '`']
            .iter()
            .any(|&quote| written.strip_prefix(quote).and_then(|rest| rest.strip_suffix(quote)).is_some_and(|inner| inner.trim().is_empty()))
    })
}

/// Whether the element is written as hidden: `aria-hidden` alone or with `true`. A value that is
/// computed may be false.
fn surely_hidden(element: &SyntaxNode, source: &str) -> bool {
    jsx::truthy_attribute(element, "aria-hidden", source).is_some_and(|attribute| {
        jsx::value(attribute).is_none_or(|value| {
            text(value).trim_matches(['{', '}', ' ', '"', '\'']) == "true"
        })
    })
}

/// What a required attribute's static value must be: one of `values` when given, and not found
/// by `invalid`. `silent_on_spread` skips an element with a spread.
#[derive(Debug, Clone)]
pub struct ValueRule {
    /// The accepted values; empty accepts any.
    pub values: BTreeSet<String>,
    /// The pattern of a rejected value.
    pub invalid: Option<JavaRegex>,
    /// Whether an element with a spread is skipped.
    pub silent_on_spread: bool,
}

/// Reports a selected element without the attribute, at the element, or with a rejected static
/// value, at the attribute or its value.
#[derive(Debug, Clone)]
pub struct JsxRequiredAttributeCheck {
    /// The elements the check reads.
    pub elements: Vec<ElementSpec>,
    /// The required attribute.
    pub attribute: String,
    /// The rule of its value.
    pub rule: ValueRule,
    /// The message of each finding.
    pub message: String,
    /// The elements that `aria-label` or `aria-labelledby` name instead of the attribute.
    pub named_by_aria: Vec<ElementSpec>,
    /// Whether an element without the attribute and with a spread is skipped.
    pub missing_on_spread: bool,
}

impl JsxRequiredAttributeCheck {
    fn violation<'t>(&self, element: &'t SyntaxNode) -> Option<&'t SyntaxNode> {
        let Some(present) = jsx::attribute_named(element, &self.attribute) else {
            let named = selected_by(&self.named_by_aria, element)
                && ["aria-label", "aria-labelledby"]
                    .iter()
                    .any(|name| jsx::attribute_named(element, name).is_some_and(|label| !empty_value(label)));
            let spread = self.missing_on_spread && jsx::has_spread(element);
            return (!named && !spread).then_some(element);
        };
        let literal = jsx::literal(present)?;
        if self
            .rule
            .invalid
            .as_ref()
            .is_some_and(|invalid| invalid.is_match(&literal))
        {
            return Some(present);
        }
        if self.rule.values.is_empty() || self.rule.values.contains(&literal) {
            return None;
        }
        jsx::value(present)
    }
}

impl RuleCheck for JsxRequiredAttributeCheck {
    fn matches(&self, root: &SyntaxNode, _unit: &SourceUnit) -> Vec<RuleMatch> {
        let nodes = jsx::tag_nodes(root)
            .into_iter()
            .filter(|element| selected_by(&self.elements, element))
            .filter(|element| !(self.rule.silent_on_spread && jsx::has_spread(element)))
            .filter_map(|element| self.violation(element))
            .collect();
        all(nodes, &self.message)
    }
}
