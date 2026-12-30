//! The JSX checks that read only an element, its attributes and its text, such as the iframe
//! sandbox, the alt text and the label of a control.
use super::jsx;
use super::subtags;
use std::collections::BTreeSet;
use ward_analysis_api::domain::ir::{SourceUnit, Span, SyntaxNode};
use ward_analysis_engine::domain::check::{RuleCheck, Visit, visits};
use ward_analysis_engine::domain::rule::RuleMatch;

const IGNORED_PUNCTUATION: [char; 9] = [',', '.', '?', '¿', '!', '‽', '¡', ';', ':'];
const REDUNDANT_WORDS: [&str; 3] = ["image", "photo", "picture"];
const LIST_CONTAINERS: [&str; 3] = ["ul", "ol", "menu"];
const FOR_ATTRIBUTES: [&str; 2] = ["for", "htmlFor"];
const LABEL_ATTRIBUTES: [&str; 3] = ["aria-label", "aria-labelledby", "alt"];
const INPUT_COMPONENTS: [&str; 7] = [
    "input", "meter", "output", "progress", "select", "textarea", "button",
];
const FONTS_PREFIX: &str = "https://fonts.googleapis.com/css";
const FORBIDDEN_DISPLAY: [&str; 3] = ["auto", "block", "fallback"];

fn at(node: &SyntaxNode, message: &str) -> RuleMatch {
    RuleMatch::at(node.span, message)
}

fn all(nodes: Vec<&SyntaxNode>, message: &str) -> Vec<RuleMatch> {
    nodes.into_iter().map(|node| at(node, message)).collect()
}

/// The text of a static value, braced or not, without its quotes.
fn static_text(raw: &str) -> Option<&str> {
    let inner = jsx::braced(raw).unwrap_or(raw);
    jsx::is_quoted(inner).then(|| jsx::unquoted(inner))
}

/// Reports a truthy `scope` attribute on a DOM element other than `th`, at the attribute.
#[derive(Debug, Clone)]
pub struct HeaderScopeCheck(pub String);

impl RuleCheck for HeaderScopeCheck {
    fn matches(&self, root: &SyntaxNode, unit: &SourceUnit) -> Vec<RuleMatch> {
        let nodes = jsx::tag_nodes(root)
            .into_iter()
            .filter(|element| jsx::is_dom_element(element) && jsx::element_name(element) != "th")
            .filter_map(|element| jsx::truthy_attribute(element, "scope", unit.text()))
            .collect();
        all(nodes, &self.0)
    }
}

/// Reports an `img` alt that says image, photo or picture, at the value, unless the image is
/// hidden.
#[derive(Debug, Clone)]
pub struct RedundantAltCheck(pub String);

impl RuleCheck for RedundantAltCheck {
    fn matches(&self, root: &SyntaxNode, unit: &SourceUnit) -> Vec<RuleMatch> {
        let source = unit.text();
        let nodes = jsx::tag_nodes(root)
            .into_iter()
            .filter(|element| jsx::element_name(element) == "img")
            .filter(|element| aria_hidden_allows(element, source))
            .filter_map(|element| jsx::attribute_named(element, "alt").and_then(jsx::value))
            .filter(|value| redundant(jsx::raw(value, source)))
            .collect();
        all(nodes, &self.0)
    }
}

fn aria_hidden_allows(element: &SyntaxNode, source: &str) -> bool {
    jsx::attribute_named(element, "aria-hidden").is_none_or(|attribute| {
        jsx::value(attribute).is_some_and(|value| is_false(jsx::raw(value, source)))
    })
}

fn is_false(raw: &str) -> bool {
    match jsx::braced(raw) {
        Some(inner) => inner == "false",
        None => jsx::is_quoted(raw) && jsx::unquoted(raw) == "false",
    }
}

fn redundant(raw: &str) -> bool {
    if !raw.starts_with('{') {
        return contains_redundant_word(unquote(raw));
    }
    let inner = jsx::java_trim(raw.get(1..raw.len().saturating_sub(1)).unwrap_or(""));
    if inner.len() >= 2 && inner.starts_with('`') && inner.ends_with('`') {
        return template_redundant(&inner[1..inner.len() - 1]);
    }
    jsx::is_quoted(inner) && contains_redundant_word(unquote(inner))
}

/// Whether a part of a template outside its `${...}` interpolations says a redundant word.
fn template_redundant(body: &str) -> bool {
    let mut rest = body;
    loop {
        let Some((before, after)) = interpolation(rest) else {
            return contains_redundant_word(rest);
        };
        if contains_redundant_word(before) {
            return true;
        }
        rest = after;
    }
}

/// The text before the first `${...}` and the text after it.
fn interpolation(text: &str) -> Option<(&str, &str)> {
    let start = text.find("${")?;
    let close = text[start + 2..].find('}')? + start + 2;
    Some((&text[..start], &text[close + 1..]))
}

fn unquote(raw: &str) -> &str {
    if jsx::is_quoted(raw) {
        jsx::unquoted(raw)
    } else {
        raw
    }
}

fn contains_redundant_word(text: &str) -> bool {
    jsx::split_spaces(text).any(|word| REDUNDANT_WORDS.contains(&word.to_lowercase().as_str()))
}

/// Reports an anchor whose accessible text is one of the ambiguous words, at its opening element.
#[derive(Debug, Clone)]
pub struct AmbiguousAnchorTextCheck {
    /// The ambiguous texts, standardized.
    pub words: BTreeSet<String>,
    /// The message of each finding.
    pub message: String,
}

impl RuleCheck for AmbiguousAnchorTextCheck {
    fn matches(&self, root: &SyntaxNode, unit: &SourceUnit) -> Vec<RuleMatch> {
        let nodes = visits(root, &|kind| kind == jsx::OPENING)
            .into_iter()
            .filter(|visit| jsx::element_name(visit.node) == "a")
            .filter(|visit| {
                visit.parent().is_some_and(|element| {
                    self.words.contains(&accessible_text(element, unit.text()))
                })
            })
            .map(|visit| visit.node)
            .collect();
        all(nodes, &self.message)
    }
}

/// The standardized text a screen reader announces for a `jsxElement`, as Biome 2.5.15's
/// `get_accessible_child_text` reads it: an element's own aria-label, or the alt of an img,
/// replaces its children's text; a hidden element contributes nothing.
#[must_use]
pub fn accessible_text(element: &SyntaxNode, source: &str) -> String {
    if let Some(own) = jsx::child(element, jsx::OPENING).and_then(|tag| tag_text(tag, source)) {
        return own;
    }
    let children: Vec<String> = element
        .children
        .iter()
        .map(|child| child_text(child, source))
        .collect();
    standardize(&children.join(" "))
}

fn child_text(child: &SyntaxNode, source: &str) -> String {
    match child.kind.as_str() {
        jsx::TEXT => jsx::raw(child, source).to_owned(),
        jsx::ELEMENT => accessible_text(child, source),
        jsx::SELF_CLOSING => tag_text(child, source).unwrap_or_default(),
        _ => String::new(),
    }
}

/// The text an opening or self-closing tag gives itself: hidden, aria-label or img alt.
fn tag_text(tag: &SyntaxNode, source: &str) -> Option<String> {
    if tag_hidden(tag, source) {
        return Some(String::new());
    }
    if let Some(text) =
        jsx::attribute_named(tag, "aria-label").and_then(|label| jsx::raw_literal(label, source))
    {
        return Some(standardize(&text));
    }
    if jsx::element_name(tag) != "img" {
        return None;
    }
    jsx::attribute_named(tag, "alt")
        .and_then(|alt| jsx::raw_literal(alt, source))
        .map(|text| standardize(&text))
}

fn tag_hidden(tag: &SyntaxNode, source: &str) -> bool {
    jsx::truthy_attribute(tag, "aria-hidden", source).is_some()
        || jsx::element_name(tag) == "input"
        && jsx::attribute_named(tag, "type")
            .and_then(|kind| jsx::raw_literal(kind, source))
            .is_some_and(|kind| kind == "hidden")
}

/// Lower-cases the text, drops the punctuation Biome drops, and collapses the spaces.
#[must_use]
pub fn standardize(text: &str) -> String {
    let plain: String = text
        .chars()
        .filter(|c| !IGNORED_PUNCTUATION.contains(c))
        .collect();
    jsx::split_spaces(&plain.to_lowercase())
        .collect::<Vec<_>>()
        .join(" ")
}

/// Reports the `lang` value of an `html` element that is not a valid language tag, at the value.
#[derive(Debug, Clone)]
pub struct ValidLangCheck(pub String);

impl RuleCheck for ValidLangCheck {
    fn matches(&self, root: &SyntaxNode, unit: &SourceUnit) -> Vec<RuleMatch> {
        let nodes = jsx::tag_nodes(root)
            .into_iter()
            .filter(|element| jsx::element_name(element) == "html")
            .filter_map(|element| jsx::attribute_named(element, "lang").and_then(jsx::value))
            .filter(|value| static_text(jsx::raw(value, unit.text())).is_some_and(invalid_tag))
            .collect();
        all(nodes, &self.0)
    }
}

fn invalid_tag(tag: &str) -> bool {
    let parts: Vec<&str> = tag.split('-').collect();
    match parts.as_slice() {
        [language] => !subtags::is_language(language),
        [language, second] => {
            !subtags::is_language(language)
                || !(subtags::is_script(second) || subtags::is_country(second))
        }
        [language, script, country] => {
            !(subtags::is_language(language)
                && subtags::is_script(script)
                && subtags::is_country(country))
        }
        _ => true,
    }
}

/// Reports a `label` without text or without a control it labels, at the element.
#[derive(Debug, Clone)]
pub struct LabelWithoutControlCheck(pub String);

impl RuleCheck for LabelWithoutControlCheck {
    fn matches(&self, root: &SyntaxNode, unit: &SourceUnit) -> Vec<RuleMatch> {
        let nodes = jsx::tags(root)
            .into_iter()
            .filter(|visit| jsx::element_name(visit.node) == "label")
            .filter(|visit| {
                let subtree = label_subtree(visit);
                !(text_node(subtree, unit.text()) && has_control(visit.node, subtree))
            })
            .map(|visit| visit.node)
            .collect();
        all(nodes, &self.0)
    }
}

fn label_subtree<'t>(visit: &Visit<'t>) -> &'t SyntaxNode {
    if visit.node.kind == jsx::OPENING {
        visit.parent().unwrap_or(visit.node)
    } else {
        visit.node
    }
}

fn text_node(node: &SyntaxNode, source: &str) -> bool {
    match node.kind.as_str() {
        jsx::TEXT | jsx::EXPRESSION_CHILD => true,
        jsx::ATTRIBUTE => label_attribute(node, source),
        jsx::ELEMENT | jsx::OPENING | jsx::SELF_CLOSING => {
            node.children.iter().any(|child| text_node(child, source))
        }
        _ => false,
    }
}

fn label_attribute(attribute: &SyntaxNode, source: &str) -> bool {
    LABEL_ATTRIBUTES.contains(&jsx::name(attribute).as_str())
        && jsx::value(attribute).is_some_and(|value| label_value(jsx::raw(value, source)))
}

fn label_value(raw: &str) -> bool {
    raw.starts_with('{') || raw.len() >= 2 && !jsx::is_blank(&raw[1..raw.len() - 1])
}

fn has_control(tag: &SyntaxNode, subtree: &SyntaxNode) -> bool {
    jsx::names(tag)
        .iter()
        .any(|name| FOR_ATTRIBUTES.contains(&name.as_str()))
        || nested_control(subtree)
}

fn nested_control(node: &SyntaxNode) -> bool {
    let kind = node.kind.as_str();
    if !(kind == jsx::ELEMENT || jsx::is_tag(kind)) {
        return false;
    }
    let own = kind != jsx::ELEMENT && INPUT_COMPONENTS.contains(&jsx::element_name(node).as_str());
    own || node
        .children
        .iter()
        .filter(|child| child.kind != jsx::ATTRIBUTE)
        .any(nested_control)
}

/// Reports an `li` whose rendered parent is an element other than a list, at the element.
#[derive(Debug, Clone)]
pub struct MisplacedListElementCheck(pub String);

impl RuleCheck for MisplacedListElementCheck {
    fn matches(&self, root: &SyntaxNode, _unit: &SourceUnit) -> Vec<RuleMatch> {
        let nodes = jsx::tags(root)
            .into_iter()
            .filter(|visit| jsx::element_name(visit.node) == "li")
            .filter(|visit| {
                // a component decides itself what element holds its children
                rendered_parent(visit).is_some_and(|name| {
                    !LIST_CONTAINERS.contains(&name.as_str())
                        && !name.starts_with(char::is_uppercase)
                        && !name.contains('.')
                })
            })
            .map(|visit| visit.node)
            .collect();
        all(nodes, &self.0)
    }
}

fn rendered_parent(visit: &Visit<'_>) -> Option<String> {
    let mut chain = visit.ancestors.as_slice();
    if visit.node.kind == jsx::OPENING && !chain.is_empty() {
        chain = &chain[..chain.len() - 1];
    }
    for ancestor in chain.iter().rev() {
        match rendered_step(ancestor) {
            Step::Rendered(name) => return Some(name),
            Step::Stop => return None,
            Step::Continue => {}
        }
    }
    None
}

/// What one ancestor says about the search for a rendered parent.
enum Step {
    /// The name of the rendered parent.
    Rendered(String),
    /// The search ends with no parent.
    Stop,
    /// The search goes on to the next ancestor.
    Continue,
}

fn rendered_step(ancestor: &SyntaxNode) -> Step {
    match ancestor.kind.as_str() {
        jsx::ELEMENT => jsx::child(ancestor, jsx::OPENING).map_or(Step::Continue, |opening| {
            // a named fragment renders its children in place, as `<>` does
            match jsx::element_name(opening).as_str() {
                "Fragment" | "React.Fragment" => Step::Continue,
                name => Step::Rendered(name.to_owned()),
            }
        }),
        jsx::FRAGMENT | jsx::EXPRESSION_CHILD | "singleExpression" => Step::Continue,
        _ => Step::Stop,
    }
}

/// Reports JSX text that starts with a semicolon and a line break, at the text.
#[derive(Debug, Clone)]
pub struct SuspiciousSemicolonCheck(pub String);

impl RuleCheck for SuspiciousSemicolonCheck {
    fn matches(&self, root: &SyntaxNode, unit: &SourceUnit) -> Vec<RuleMatch> {
        let nodes = visits(root, &|kind| kind == jsx::ELEMENT || kind == jsx::FRAGMENT)
            .into_iter()
            .flat_map(|visit| visit.node.children.iter())
            .filter(|child| child.kind == jsx::TEXT)
            .filter(|child| {
                let raw = jsx::raw(child, unit.text());
                raw.starts_with(";\n") || raw.starts_with(";\r")
            })
            .collect();
        all(nodes, &self.0)
    }
}

/// Reports a Google Fonts link whose `display` is missing or blocks the text, at the value from
/// its opening quote.
#[derive(Debug, Clone)]
pub struct GoogleFontDisplayCheck(pub String);

impl GoogleFontDisplayCheck {
    fn at(&self, value: &SyntaxNode, source: &str) -> RuleMatch {
        let raw = jsx::raw(value, source);
        let shift = raw.chars().position(|c| c == '"' || c == '\'').unwrap_or(0);
        let span = value.span;
        let shifted = Span::new(
            span.start_line(),
            span.start_column() + shift,
            span.end_line(),
            span.end_column(),
            span.start_offset() + shift,
            span.end_offset(),
        )
        .unwrap_or(span);
        RuleMatch::at(shifted, self.0.clone())
    }
}

impl RuleCheck for GoogleFontDisplayCheck {
    fn matches(&self, root: &SyntaxNode, unit: &SourceUnit) -> Vec<RuleMatch> {
        let source = unit.text();
        jsx::tag_nodes(root)
            .into_iter()
            .filter(|element| jsx::element_name(element) == "link")
            .filter_map(|element| jsx::attribute_named(element, "href").and_then(jsx::value))
            .filter(|value| bad_display(static_text(jsx::raw(value, source)).unwrap_or("")))
            .map(|value| self.at(value, source))
            .collect()
    }
}

fn bad_display(href: &str) -> bool {
    if !href.starts_with(FONTS_PREFIX) {
        return false;
    }
    let query = href.rsplit('?').next().unwrap_or("");
    query
        .split('&')
        .find(|parameter| parameter.starts_with("display="))
        .is_none_or(|parameter| {
            FORBIDDEN_DISPLAY
                .iter()
                .any(|value| parameter.ends_with(value))
        })
}

/// Reports an `iframe` sandbox that allows both scripts and the same origin, at the attribute.
#[derive(Debug, Clone)]
pub struct UnsafeIframeSandboxCheck(pub String);

impl RuleCheck for UnsafeIframeSandboxCheck {
    fn matches(&self, root: &SyntaxNode, unit: &SourceUnit) -> Vec<RuleMatch> {
        let nodes = jsx::tag_nodes(root)
            .into_iter()
            .filter(|element| jsx::element_name(element) == "iframe")
            .flat_map(jsx::attributes)
            .filter(|attribute| jsx::name(attribute) == "sandbox")
            .filter(|attribute| {
                let tokens: Vec<String> = jsx::tokens(attribute, unit.text())
                    .iter()
                    .map(|token| token.to_lowercase())
                    .collect();
                tokens.iter().any(|token| token == "allow-scripts")
                    && tokens.iter().any(|token| token == "allow-same-origin")
            })
            .collect();
        all(nodes, &self.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_google_fonts_link_needs_a_display_that_swaps() {
        assert!(bad_display(
            "https://fonts.googleapis.com/css2?family=Roboto"
        ));
        assert!(bad_display(
            "https://fonts.googleapis.com/css2?family=A&display=block"
        ));
        assert!(!bad_display(
            "https://fonts.googleapis.com/css2?family=A&display=swap"
        ));
        assert!(!bad_display("https://example.com/?display=auto"));
    }

    #[test]
    fn a_language_tag_is_read_by_its_subtags() {
        assert!(!invalid_tag("en"));
        assert!(!invalid_tag("en-US"));
        assert!(invalid_tag("en-"));
        assert!(invalid_tag("xx"));
    }

    #[test]
    fn accessible_text_and_alt_words_are_standardized() {
        assert_eq!(standardize("  Click   HERE! "), "click here");
        assert!(template_redundant("a ${x} photo"));
        assert!(!template_redundant("a ${photo} b"));
        assert!(redundant("\"An Image of me\""));
        assert!(!redundant("{alt}"));
    }
}
