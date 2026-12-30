//! Reading JSX elements and their attributes, shared by the checks of this family. A spread
//! attribute is not an attribute here: it is a separate node the checks do not read.
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::{Visit, leaf_text, text, visits};

/// The kind of an opening element, which carries the attributes of an element with children.
pub const OPENING: &str = "jsxOpeningElement";
/// The kind of a self-closing element.
pub const SELF_CLOSING: &str = "jsxSelfClosingElement";
/// The kind of an element with an opening and a closing tag.
pub const ELEMENT: &str = "jsxElement";
/// The kind of a closing tag.
pub const CLOSING: &str = "jsxClosingElement";
/// The kind of a fragment.
pub const FRAGMENT: &str = "jsxFragment";
/// The kind of a text child.
pub const TEXT: &str = "jsxText";
/// The kind of an expression child.
pub const EXPRESSION_CHILD: &str = "jsxExpressionContainer";
/// The kind of one attribute.
pub const ATTRIBUTE: &str = "jsxAttribute";

const SPREAD: &str = "jsxSpreadAttribute";
const VALUE: &str = "jsxAttributeValue";
const NAME: &str = "jsxElementName";
const TOKEN: &str = "JsxIdentifier";
const FALSY_EXPRESSIONS: [&str; 4] = ["false", "null", "undefined", "0"];

/// Whether `kind` is that of an element that carries attributes.
#[must_use]
pub fn is_tag(kind: &str) -> bool {
    kind == OPENING || kind == SELF_CLOSING
}

/// Every opening and self-closing element under `root`, in source order.
#[must_use]
pub fn tags(root: &SyntaxNode) -> Vec<Visit<'_>> {
    visits(root, &is_tag)
}

/// The opening and self-closing elements under `root`, without their ancestors.
#[must_use]
pub fn tag_nodes(root: &SyntaxNode) -> Vec<&SyntaxNode> {
    tags(root).into_iter().map(|visit| visit.node).collect()
}

/// The first direct child of `node` of `kind`.
#[must_use]
pub fn child<'t>(node: &'t SyntaxNode, kind: &str) -> Option<&'t SyntaxNode> {
    node.children.iter().find(|child| child.kind == kind)
}

/// The attribute nodes of an element, in source order.
#[must_use]
pub fn attributes(element: &SyntaxNode) -> Vec<&SyntaxNode> {
    element
        .children
        .iter()
        .filter(|child| child.kind == ATTRIBUTE)
        .collect()
}

/// The names of the attributes of an element, in source order.
#[must_use]
pub fn names(element: &SyntaxNode) -> Vec<String> {
    attributes(element).into_iter().map(name).collect()
}

/// The first attribute of the element with this name.
#[must_use]
pub fn attribute_named<'t>(element: &'t SyntaxNode, wanted: &str) -> Option<&'t SyntaxNode> {
    attributes(element)
        .into_iter()
        .find(|attribute| name(attribute) == wanted)
}

/// Whether the element has an attribute with this name.
#[must_use]
pub fn has_attribute(element: &SyntaxNode, wanted: &str) -> bool {
    attribute_named(element, wanted).is_some()
}

/// Whether an attribute node of the element holds a spread.
#[must_use]
pub fn has_spread(element: &SyntaxNode) -> bool {
    attributes(element).into_iter().any(is_spread)
}

/// The expression that a spread attribute spreads.
#[must_use]
pub fn spread_value(attribute: &SyntaxNode) -> Option<&SyntaxNode> {
    child(attribute, SPREAD)?.children.iter().find(|part| part.kind == "singleExpression")
}

/// The properties of an object literal that writes each key, each with whether its value is null or
/// undefined; none for any other expression or an object with a spread, a method or a computed key.
#[must_use]
pub fn written_properties(value: &SyntaxNode) -> Option<Vec<(String, bool)>> {
    let [object] = value.children.as_slice() else {
        return None;
    };
    if object.kind != "objectLiteral" {
        return None;
    }
    let parts = object.children.iter().filter(|part| !matches!(part.kind.as_str(), "'{'" | "'}'" | "','"));
    parts.map(written_property).collect()
}

fn written_property(property: &SyntaxNode) -> Option<(String, bool)> {
    let (key, value) = match property.children.as_slice() {
        [shorthand] if shorthand.kind == "identifierOrKeyWord" => (shorthand, None),
        [key, colon, value] if key.kind == "propertyName" && colon.kind == "':'" => (key, Some(value)),
        _ => return None,
    };
    let name = text(key).trim_matches(['"', '\'']).to_owned();
    let null = value.is_some_and(|value| matches!(text(value).as_str(), "null" | "undefined"));
    Some((name, null))
}

fn is_spread(attribute: &SyntaxNode) -> bool {
    attribute.children.iter().any(|child| child.kind == SPREAD)
}

/// The element's name as written, such as `a` or `ui.Input`; empty when unknown.
#[must_use]
pub fn element_name(element: &SyntaxNode) -> String {
    child(element, NAME).map(text).unwrap_or_default()
}

/// The attribute's name as written, namespaced names joined by a colon, such as `id`.
#[must_use]
pub fn name(attribute: &SyntaxNode) -> String {
    attribute
        .children
        .iter()
        .filter(|child| child.kind == TOKEN)
        .map(text)
        .collect::<Vec<_>>()
        .join(":")
}

/// The attribute's value node, if it has one.
#[must_use]
pub fn value(attribute: &SyntaxNode) -> Option<&SyntaxNode> {
    child(attribute, VALUE)
}

/// The text of the value node, empty when the attribute has none.
#[must_use]
pub fn value_text(attribute: &SyntaxNode) -> String {
    value(attribute).map(text).unwrap_or_default()
}

/// Whether the text is a string in single or double quotes.
#[must_use]
pub fn is_quoted(text: &str) -> bool {
    let bytes = text.as_bytes();
    bytes.len() >= 2 && matches!(bytes[0], b'"' | b'\'') && bytes[bytes.len() - 1] == bytes[0]
}

/// The text between the quotes of a quoted text.
#[must_use]
pub fn unquoted(text: &str) -> &str {
    &text[1..text.len() - 1]
}

/// The text inside the braces of `{...}`, trimmed, or `None` when the text is not braced.
#[must_use]
pub fn braced(raw: &str) -> Option<&str> {
    (raw.len() >= 2 && raw.starts_with('{') && raw.ends_with('}'))
        .then(|| java_trim(&raw[1..raw.len() - 1]))
}

/// The text of a string literal value without its quotes, or `None` for any other value.
#[must_use]
pub fn literal(attribute: &SyntaxNode) -> Option<String> {
    let written = value(attribute).map(text)?;
    is_quoted(&written).then(|| unquoted(&written).to_owned())
}

/// The raw source text of a node, quotes or braces included.
#[must_use]
pub fn raw<'s>(node: &'s SyntaxNode, source: &'s str) -> &'s str {
    // a single token, such as a string value, is its own source text; finding it in the source
    // counts the characters from the start of the file
    let mut token = node;
    while let [only] = token.children.as_slice() {
        token = only;
    }
    if token.children.is_empty() && token.span == node.span {
        return leaf_text(token);
    }
    node.span
        .byte_range(source)
        .map_or("", |range| &source[range])
}

/// The text between the quotes of a static attribute value, read from the source so that its
/// spaces survive; `None` for a dynamic value. Biome reads a JSX string value this way.
#[must_use]
pub fn raw_literal(attribute: &SyntaxNode, source: &str) -> Option<String> {
    literal(attribute)?;
    let written = raw(value(attribute)?, source);
    (written.len() >= 2).then(|| written[1..written.len() - 1].to_owned())
}

/// The whitespace-separated tokens of a static attribute value, as [`raw_literal`] reads it.
#[must_use]
pub fn tokens(attribute: &SyntaxNode, source: &str) -> Vec<String> {
    raw_literal(attribute, source)
        .map(|inner| split_spaces(&inner).map(str::to_owned).collect())
        .unwrap_or_default()
}

/// Whether the element is a DOM element: a lower-case name, not a component or a member.
#[must_use]
pub fn is_dom_element(element: &SyntaxNode) -> bool {
    let name = element_name(element);
    name.chars().next().is_some_and(char::is_lowercase) && !name.contains('.')
}

/// The first attribute with this name when it is truthy, as Biome 2.5.15's `has_truthy_attribute`
/// reads it: no value, or a value that is not a static falsy one, and no spread after it.
#[must_use]
pub fn truthy_attribute<'t>(
    element: &'t SyntaxNode,
    wanted: &str,
    source: &str,
) -> Option<&'t SyntaxNode> {
    let attribute = kept_attribute(element, wanted)?;
    value(attribute).is_none_or(|found| !falsy(raw(found, source))).then_some(attribute)
}

/// The attribute named `wanted` when no spread after it may replace it.
#[must_use]
pub fn kept_attribute<'t>(element: &'t SyntaxNode, wanted: &str) -> Option<&'t SyntaxNode> {
    let all = attributes(element);
    let index = all.iter().position(|attribute| name(attribute) == wanted)?;
    let overridden = all[index + 1..].iter().any(|later| is_spread(later));
    (!overridden).then(|| all[index])
}

fn falsy(raw: &str) -> bool {
    braced(raw).map_or_else(
        || falsy_quoted(raw),
        |inner| FALSY_EXPRESSIONS.contains(&inner) || falsy_quoted(inner),
    )
}

/// A quoted string that is empty or reads `false`.
fn falsy_quoted(text: &str) -> bool {
    is_quoted(text) && matches!(unquoted(text), "" | "false")
}

/// Whether `c` is a whitespace character of `java.util.regex`'s `\s`.
#[must_use]
pub const fn is_java_space(c: char) -> bool {
    matches!(c, ' ' | '\t' | '\n' | '\u{b}' | '\u{c}' | '\r')
}

/// The text without the leading and trailing characters `String#trim` removes.
#[must_use]
pub fn java_trim(text: &str) -> &str {
    text.trim_matches(|c: char| c <= ' ')
}

/// The non-empty runs of the text between `\s` characters.
pub fn split_spaces(text: &str) -> impl Iterator<Item = &str> {
    text.split(is_java_space).filter(|part| !part.is_empty())
}

/// Whether the text is empty or only whitespace, as `String#isBlank` reads it.
#[must_use]
pub fn is_blank(text: &str) -> bool {
    text.chars().all(char::is_whitespace)
}
