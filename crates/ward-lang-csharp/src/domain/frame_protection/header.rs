//! The writes of `X-Frame-Options` and `Content-Security-Policy` that one file holds, and whatever
//! else of it could undo a header or answer past the filter that writes it.

use super::literal::Literals;
use crate::domain::syntax::{descendants_of, is_assignment, text};
use ward_analysis_api::domain::ir::{Span, SyntaxNode};

/// One of the two headers that stop other sites framing a page.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Header {
    FrameOptions,
    Policy,
}

/// How each header is named, in lower case.
const NAMES: [(Header, &str); 4] = [
    (Header::FrameOptions, "\"x-frame-options\""),
    (Header::FrameOptions, "headernames.xframeoptions"),
    (Header::Policy, "\"content-security-policy\""),
    (Header::Policy, "headernames.contentsecuritypolicy"),
];

impl Header {
    pub fn named(written: &str) -> Option<Self> {
        let written = written.to_ascii_lowercase();
        NAMES.iter().find(|(_, name)| written == *name).map(|(header, _)| *header)
    }

    const fn property(self) -> &'static str {
        match self {
            Self::FrameOptions => ".xframeoptions=",
            Self::Policy => ".contentsecuritypolicy=",
        }
    }
}

/// What a file does to the two headers and to what writes them.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct Writes {
    pub frame_options: usize,
    pub policy: usize,
    /// A write whose value does not stop other sites, or cannot be read.
    pub weak: bool,
    /// It takes headers away, or clears the response.
    pub strips: bool,
    /// It gives a result that may be a page.
    pub replaces: bool,
}

/// The header that `written`, what follows `.Headers` in a statement, sets and what value it takes,
/// with its quotes, in lower case.
fn set(written: &str, literals: &Literals, at: &Span) -> Option<(Header, String)> {
    let written = written.to_ascii_lowercase();
    let written = written.strip_suffix(';').unwrap_or(&written);
    NAMES.iter().find_map(|(header, name)| {
        let value = [".append(", ".add("].iter().find_map(|call| written.strip_prefix(call)?.strip_prefix(name)?.strip_prefix(',')?.strip_suffix(')'));
        let value = value.or_else(|| written.strip_prefix('[')?.strip_prefix(name)?.strip_prefix("]="));
        let value = value.or_else(|| written.strip_prefix(header.property()));
        // only a policy is read from a name
        let named = |value| literals.text(value, at).filter(|_| *header == Header::Policy).unwrap_or(value);
        value.map(|value| (*header, named(value).to_owned()))
    })
}

/// Whether the value of a header is one literal.
fn literal(value: &str) -> Option<&str> {
    let inner = value.strip_prefix('"')?.strip_suffix('"')?;
    (!inner.contains('"')).then_some(inner)
}

fn stops_framing(header: Header, value: &str) -> bool {
    let Some(value) = literal(value) else { return false };
    match header {
        Header::FrameOptions => value == "deny" || value == "sameorigin",
        Header::Policy => ancestors(value).is_some_and(|allowed| allowed == "'none'" || allowed == "'self'"),
    }
}

/// The sources of `frame-ancestors` in a policy, without the spaces the node text drops.
fn ancestors(policy: &str) -> Option<&str> {
    policy.split(';').find_map(|directive| directive.trim().strip_prefix("frame-ancestors")).map(str::trim)
}

/// The header that `written` sets to a value that stops other sites.
pub(super) fn protects(written: &str, literals: &Literals, at: &Span) -> Option<Header> {
    set(written, literals, at).filter(|(header, value)| stops_framing(*header, value)).map(|(header, _)| header)
}

impl Writes {
    pub(super) fn of(root: &SyntaxNode, literals: &Literals) -> Self {
        let written = text(root);
        let lower = written.to_ascii_lowercase();
        let count = |header: Header| {
            NAMES.iter().filter(|(of, _)| *of == header).map(|(_, name)| {
                let indexed = format!("[{name}]=");
                let by_index = lower.match_indices(&indexed).filter(|(at, _)| !lower[at + indexed.len()..].starts_with('=')).count();
                by_index + [".append(", ".add(", ".tryadd("].iter().map(|call| lower.matches(&format!("{call}{name}")).count()).sum::<usize>()
            }).sum::<usize>() + lower.matches(header.property()).count()
        };
        let (frame_options, policy) = (count(Header::FrameOptions), count(Header::Policy));
        // A write that is read is one statement on `.Headers`; a policy without `frame-ancestors`
        // takes nothing from the other header.
        let read = descendants_of(root, "expression_statement")
            .into_iter()
            .filter_map(|statement| set(text(statement).split_once(".Headers")?.1, literals, &statement.span))
            .filter(|(header, value)| stops_framing(*header, value) || *header == Header::Policy && literal(value).is_some_and(|value| ancestors(value).is_none()))
            .count();
        let strips = ["Headers.Remove(", "Headers.Clear(", "Response.Clear("].iter().any(|taken| written.contains(taken));
        let replaces = ["newViewResult", "newPartialViewResult"].iter().any(|made| written.contains(made)) || descendants_of(root, "expression").into_iter().any(gives_a_result);
        Self { frame_options, policy, weak: frame_options + policy > read, strips, replaces }
    }
}

/// The results of the framework that are no page. A filter outside the action that gives one of
/// these keeps no view from being sent without the header.
const NO_PAGE: [&str; 21] = [
    "BadRequestObjectResult", "BadRequestResult", "ChallengeResult", "ConflictObjectResult", "ConflictResult", "EmptyResult", "ForbidResult",
    "HttpNotFoundResult", "HttpStatusCodeResult", "HttpUnauthorizedResult", "JsonResult", "LocalRedirectResult", "NoContentResult",
    "NotFoundObjectResult", "NotFoundResult", "ObjectResult", "RedirectResult", "RedirectToActionResult", "RedirectToRouteResult",
    "StatusCodeResult", "UnauthorizedResult",
];

/// `context.Result = …` with anything that may be a page: an exception or an authorization filter
/// that sets one is answered without the attribute of the controller.
fn gives_a_result(node: &SyntaxNode) -> bool {
    if !is_assignment(node) {
        return false;
    }
    let (Some(target), Some(value)) = (node.children.first(), node.children.last()) else { return false };
    let value = text(value);
    let other = value == "null" || value.strip_prefix("new").is_some_and(|made| NO_PAGE.contains(&made.split(['(', '{']).next().unwrap_or_default().rsplit('.').next().unwrap_or_default()));
    text(target).ends_with(".Result") && !other
}
