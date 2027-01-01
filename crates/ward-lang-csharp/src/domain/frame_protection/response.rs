//! What a file writes to a response: raw bytes, and the content types it gives.

use super::chain::{Chain, Link, sole_chain, type_name};
use super::content::is_written;
use super::objects::Objects;
use super::tables::{CONTENT_CALLS, CONTENT_RESULTS};
use super::values::Values;
use crate::domain::syntax::{child, children, is_assignment, text};
use ward_analysis_api::domain::ir::SyntaxNode;

/// The content type a method such as `Results.File(..)` or a result is given second.
const CONTENT_TYPE_ARGUMENT: usize = 1;

fn is_response(objects: &Objects, chain: &Chain) -> bool {
    chain.names("Response") || chain.root_name().is_some_and(|root| objects.responses.contains(&root))
}

/// Whether the chain writes raw bytes or text to a response.
pub fn writes_raw(objects: &Objects, chain: &Chain) -> bool {
    let writes = chain.names("Body") || chain.names("BodyWriter") || chain.calls().any(|(_, m, _)| matches!(m.as_str(), "WriteAsync" | "SendFileAsync" | "Write"));
    writes && is_response(objects, chain)
}

/// Whether `target` is `..Response.ContentType`, `..Response.Headers.ContentType` or
/// `..Response.Headers["Content-Type"]`.
pub fn is_content_type(objects: &Objects, target: &SyntaxNode) -> bool {
    let Some(chain) = sole_chain(target) else { return false };
    let named = matches!(chain.links.last(), Some(Link::Member(m, _)) if m == "ContentType");
    let header = matches!(chain.links.last(), Some(Link::Index(key)) if key.iter().any(|a| text(a).eq_ignore_ascii_case("\"Content-Type\"")));
    (named || header) && is_response(objects, &chain)
}

fn argument_name(argument: &SyntaxNode) -> Option<String> {
    child(argument, "argument_name").and_then(|n| child(n, "identifier")).map(text)
}

/// Whether the content type given to `Results.File(..)` and its like is one the file does not write.
pub fn unwritten_argument(values: &Values, chain: &Chain) -> bool {
    chain.calls().any(|(at, _, arguments)| {
        let Some(method) = chain.called(at).filter(|m| CONTENT_CALLS.contains(&m.as_str())) else { return false };
        let receiver = chain.root_name();
        let on_results = at == 1 && matches!(receiver.as_deref(), Some("Results" | "TypedResults" | "this"));
        if !(on_results || at == 0 && receiver.as_deref() == Some(method.as_str())) {
            return false;
        }
        let named = arguments.iter().find(|a| argument_name(a).as_deref() == Some("contentType"));
        let second = || arguments.get(CONTENT_TYPE_ARGUMENT).filter(|a| argument_name(a).is_none());
        named.or_else(second).and_then(|a| child(a, "argument_value")).is_some_and(|value| !is_written(value, values))
    })
}

/// Whether a result made with an initializer or a constructor is given a content type the file does
/// not write.
pub fn unwritten_result(values: &Values, node: &SyntaxNode) -> bool {
    let Some(kind) = child(node, "type_").and_then(type_name).filter(|k| CONTENT_RESULTS.contains(&k.as_str())) else { return false };
    let constructed: Vec<&SyntaxNode> = child(node, "argument_list").map(|l| children(l, "argument").collect()).unwrap_or_default();
    let argument = constructed.get(CONTENT_TYPE_ARGUMENT).filter(|_| kind != "ContentResult").and_then(|a| child(a, "argument_value"));
    argument.into_iter().chain(initialized(node)).any(|value| !is_written(value, values))
}

/// The values `ContentType` is given inside an initializer.
fn initialized(node: &SyntaxNode) -> Vec<&SyntaxNode> {
    let mut found = Vec::new();
    let mut pending = vec![node];
    while let Some(next) = pending.pop() {
        let named = next.children.first().is_some_and(|c| text(c) == "ContentType");
        if named && (is_assignment(next) || next.kind == "member_initializer") {
            found.extend(next.children.last());
        }
        pending.extend(&next.children);
    }
    found
}
