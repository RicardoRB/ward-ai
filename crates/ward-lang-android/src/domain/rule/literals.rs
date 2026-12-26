//! The checks of literal values that resources and the manifest write: a credential in a string or
//! in the value of a manifest entry, and a `http://` address.
use super::nodes::{ANDROID, attribute, attributes, elements, local, name, prefix, value};
use crate::domain::syntax;
use regex::Regex;
use ward_analysis_api::domain::ir::{Certainty, SourceUnit, SyntaxNode};
use ward_analysis_engine::domain::check::RuleCheck;
use ward_analysis_engine::domain::rule::RuleMatch;

const MIN_SECRET_LENGTH: usize = 6;
const SYMBOLS: &str = "!@#$%^&*_-+=/";
/// Hosts that name the local machine or the emulator's host: no network carries that traffic.
const LOCAL_HOSTS: [&str; 5] = ["localhost", "127.0.0.1", "10.0.2.2", "0.0.0.0", "[::1]"];
/// Hosts whose address is an XML namespace or a schema, never fetched.
const SCHEMA_HOSTS: [&str; 5] = ["schemas.android.com", "www.w3.org", "xmlpull.org", "ns.adobe.com", "schemas.microsoft.com"];

/// Finds a string resource or a manifest `meta-data` whose name says it holds a credential and
/// whose value is written in the file: a value without spaces, at least six characters long, with a
/// letter and a digit or a symbol, that is not a reference (`@`, `?`) or a format placeholder. A
/// label such as `Password` or a sentence is text for a screen and is not read. The name decides
/// what the value is, so every finding is of low certainty.
pub struct HardcodedValueCheck {
    names: Regex,
    message: String,
}

impl HardcodedValueCheck {
    /// A check for the names that `pattern` matches, case-insensitively, as a word of the name.
    pub fn new(pattern: &str, message: String) -> Result<Self, regex::Error> {
        Ok(Self { names: Regex::new(&format!("(?i){pattern}"))?, message })
    }

    fn named(&self, written: &str) -> bool {
        self.names.is_match(written)
    }
}

fn secret_shaped(text: &str) -> bool {
    let plain = !text.chars().any(char::is_whitespace) && text.chars().count() >= MIN_SECRET_LENGTH;
    let reference = text.starts_with('@') || text.starts_with('?') || text.contains('%') || text.contains("${");
    plain
        && !reference
        && text.chars().any(char::is_alphabetic)
        && text.chars().any(|c| c.is_ascii_digit() || SYMBOLS.contains(c))
}

fn text_of(element: &SyntaxNode) -> Option<(&SyntaxNode, &str)> {
    let mut texts = element.children.iter().filter(|child| child.kind == syntax::TEXT);
    let first = texts.next()?;
    texts.next().is_none().then_some((first, value(first).trim()))
}

impl RuleCheck for HardcodedValueCheck {
    fn matches(&self, root: &SyntaxNode, _unit: &SourceUnit) -> Vec<RuleMatch> {
        let mut found = Vec::new();
        for element in elements(root) {
            let at = match name(element) {
                "string" => attribute(element, "", "name")
                    .filter(|named| self.named(value(named)))
                    .and_then(|_| text_of(element))
                    .filter(|(_, written)| secret_shaped(written))
                    .map(|_| element.span),
                "meta-data" => attribute(element, ANDROID, "name")
                    .filter(|named| self.named(value(named)))
                    .and_then(|_| attribute(element, ANDROID, "value"))
                    .filter(|written| secret_shaped(value(written)))
                    .map(|written| written.span),
                _ => None,
            };
            found.extend(at.map(|span| RuleMatch::at(span, self.message.clone()).with_certainty(Certainty::Low)));
        }
        found
    }
}

/// Finds an address written with `http://` in the text of a resource or in an attribute value, other
/// than the namespace of an XML file, a schema host, or an address that stays on the machine.
pub struct CleartextUrlCheck;

/// The scheme of an unencrypted web address.
const HTTP_SCHEME: &str = "http://";

fn cleartext(text: &str) -> bool {
    let trimmed = text.trim();
    let Some(rest) = trimmed
        .get(..HTTP_SCHEME.len())
        .filter(|head| head.eq_ignore_ascii_case(HTTP_SCHEME))
        .map(|_| &trimmed[HTTP_SCHEME.len()..])
    else {
        return false;
    };
    let host = rest.split(['/', ':', '?', '#']).next().unwrap_or("").to_ascii_lowercase();
    let host = if rest.starts_with('[') { rest.split(']').next().map_or(String::new(), |inner| format!("{inner}]")) } else { host };
    !host.is_empty() && !LOCAL_HOSTS.contains(&host.as_str()) && !SCHEMA_HOSTS.contains(&host.as_str())
}

impl RuleCheck for CleartextUrlCheck {
    fn matches(&self, root: &SyntaxNode, _unit: &SourceUnit) -> Vec<RuleMatch> {
        let message = "this address uses http://, so the traffic is not encrypted; use https://";
        let mut found = Vec::new();
        for element in elements(root) {
            let attributed = attributes(element).filter(|attr| prefix(attr) != "xmlns" && prefix(attr) != "tools" && local(attr) != "xmlns");
            found.extend(attributed.filter(|attr| cleartext(value(attr))).map(|attr| RuleMatch::at(attr.span, message)));
            let texts = element.children.iter().filter(|child| child.kind == syntax::TEXT);
            found.extend(texts.filter(|text| cleartext(value(text))).map(|text| RuleMatch::at(text.span, message)));
        }
        found
    }
}
