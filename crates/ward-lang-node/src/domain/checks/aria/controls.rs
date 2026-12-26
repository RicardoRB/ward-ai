//! The JSX checks of controls and links: autofocus, the target of a link, and autocomplete.
use super::attributes::{all, named_at};
use super::jsx;
use std::collections::BTreeSet;
use ward_analysis_api::domain::ir::{SourceUnit, SyntaxNode};
use ward_analysis_engine::domain::check::{RuleCheck, text, visits};
use ward_analysis_engine::domain::rule::RuleMatch;

/// What separates the scheme of a URL from its host.
const SCHEME_SEPARATOR: &str = "://";

/// Reports an `autoFocus` attribute on a DOM element outside a dialog or popover, at the
/// attribute.
#[derive(Debug, Clone)]
pub struct AutofocusCheck(pub String);

impl RuleCheck for AutofocusCheck {
    fn matches(&self, root: &SyntaxNode, _unit: &SourceUnit) -> Vec<RuleMatch> {
        visits(root, &|kind| kind == jsx::ATTRIBUTE)
            .into_iter()
            .filter(|visit| has_token(visit.node, "autoFocus"))
            .filter(|visit| autofocus_reportable(&visit.ancestors))
            .map(|visit| named_at(visit.node, &self.0))
            .collect()
    }
}

fn autofocus_reportable(ancestors: &[&SyntaxNode]) -> bool {
    let Some((own, above)) = ancestors.split_last() else {
        return false;
    };
    jsx::is_dom_element(own)
        && !above
            .iter()
            .filter(|node| node.kind == jsx::ELEMENT)
            .filter_map(|wrapper| jsx::child(wrapper, jsx::OPENING))
            .filter(|opening| !std::ptr::eq(*opening, *own))
            .any(exempts_descendants)
}

fn exempts_descendants(element: &SyntaxNode) -> bool {
    let name = jsx::element_name(element);
    let last = name.rsplit('.').next().unwrap_or("");
    last.eq_ignore_ascii_case("dialog")
        || element
            .children
            .iter()
            .any(|child| child.kind == jsx::ATTRIBUTE && has_token(child, "popover"))
}

fn has_token(attribute: &SyntaxNode, wanted: &str) -> bool {
    attribute
        .children
        .iter()
        .any(|child| child.kind == "JsxIdentifier" && text(child) == wanted)
}

/// Reports an `a` or `area` with `target="_blank"` and an unsafe `rel`, at the target attribute.
#[derive(Debug, Clone)]
pub struct BlankTargetCheck {
    /// The hosts whose links may open without `noopener`.
    pub allow_domains: BTreeSet<String>,
    /// Whether `noreferrer` is as safe as `noopener`.
    pub allow_no_referrer: bool,
    /// The message of each finding.
    pub message: String,
}

impl BlankTargetCheck {
    fn violation<'t>(&self, element: &'t SyntaxNode) -> Option<&'t SyntaxNode> {
        let target = jsx::attribute_named(element, "target")
            .filter(|target| jsx::literal(target).is_some_and(|value| value == "_blank"))?;
        let href = jsx::attribute_named(element, "href")?;
        (!self.exempt(element, href)).then_some(target)
    }

    fn exempt(&self, element: &SyntaxNode, href: &SyntaxNode) -> bool {
        let rel = jsx::attribute_named(element, "rel");
        let dynamic = rel.is_some_and(|found| jsx::literal(found).is_none());
        dynamic
            || self.allowed_host(jsx::literal(href).as_deref())
            || self.safe_rel(&rel.and_then(jsx::literal).unwrap_or_default())
    }

    fn safe_rel(&self, rel: &str) -> bool {
        let relation = rel.to_lowercase();
        relation.contains("noopener") || self.allow_no_referrer && relation.contains("noreferrer")
    }

    fn allowed_host(&self, href: Option<&str>) -> bool {
        let host = href.map(host).unwrap_or_default();
        !host.is_empty()
            && self
                .allow_domains
                .iter()
                .map(|domain| domain.to_lowercase())
                .any(|domain| host == domain || host.ends_with(&format!(".{domain}")))
    }
}

fn host(url: &str) -> String {
    let rest = if let Some(start) = url.find(SCHEME_SEPARATOR) {
        &url[start + SCHEME_SEPARATOR.len()..]
    } else if let Some(rest) = url.strip_prefix("//") {
        rest
    } else {
        return String::new();
    };
    let authority = rest.find(['/', '?', '#']).map_or(rest, |end| &rest[..end]);
    let without_user = authority.rsplit('@').next().unwrap_or(authority);
    let host = without_user.split(':').next().unwrap_or(without_user);
    host.to_lowercase()
}

impl RuleCheck for BlankTargetCheck {
    fn matches(&self, root: &SyntaxNode, _unit: &SourceUnit) -> Vec<RuleMatch> {
        jsx::tag_nodes(root)
            .into_iter()
            .filter(|element| matches!(jsx::element_name(element).as_str(), "a" | "area"))
            .filter_map(|element| self.violation(element))
            .map(|target| named_at(target, &self.message))
            .collect()
    }
}

/// Reports an `input` autocomplete value that is not a valid autofill token list, at the
/// attribute.
#[derive(Debug, Clone)]
pub struct ValidAutocompleteCheck(pub String);

impl RuleCheck for ValidAutocompleteCheck {
    fn matches(&self, root: &SyntaxNode, unit: &SourceUnit) -> Vec<RuleMatch> {
        let nodes = jsx::tag_nodes(root)
            .into_iter()
            .filter(|element| jsx::element_name(element) == "input")
            .filter_map(|element| {
                jsx::attribute_named(element, "autocomplete")
                    .or_else(|| jsx::attribute_named(element, "autoComplete"))
            })
            .filter(|attribute| invalid_autocomplete(attribute, unit.text()))
            .collect();
        all(nodes, &self.0)
    }
}

fn invalid_autocomplete(attribute: &SyntaxNode, source: &str) -> bool {
    let Some(written) = jsx::value(attribute).map(|value| jsx::raw(value, source)) else {
        return false;
    };
    let inner = jsx::braced(written).unwrap_or(written);
    if !jsx::is_quoted(inner) {
        return false;
    }
    let tokens: Vec<&str> = jsx::split_spaces(jsx::unquoted(inner)).collect();
    tokens != ["none"] && !super::autofill::valid_tokens(&tokens)
}
