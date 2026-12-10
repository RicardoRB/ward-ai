//! Responses that declare a JSON content type, whose body writes are not injection sinks.

use super::calls::arguments_of;
use super::names::identifier_of;
use super::syntax::text;
use std::sync::LazyLock;
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::regex::JavaRegex;

pub(super) const NAME: &str = "<json-body>";
const HEADER_CALLS: [&str; 3] = ["setHeader", "addHeader", "header"];
const WRITES: [&str; 6] = ["write", "print", "println", "append", "printf", "format"];
const BODY_TYPES: [&str; 3] = [
    "java.io.PrintWriter",
    "javax.servlet.ServletOutputStream",
    "jakarta.servlet.ServletOutputStream",
];

fn regex(source: &str) -> JavaRegex {
    JavaRegex::new(source).unwrap_or_else(|error| panic!("invalid built-in pattern: {error}"))
}

fn collect<'a>(node: &'a SyntaxNode, calls: &mut Vec<&'a SyntaxNode>) {
    if node.kind == "methodCall" {
        calls.push(node);
    }
    node.children.iter().for_each(|child| collect(child, calls));
}

static JSON_LITERAL: LazyLock<JavaRegex> =
    LazyLock::new(|| regex("^\"application/(?:[\\w.-]+\\+)?json(?:;[^\"]*)?\"$"));
static JSON_CONSTANT: LazyLock<JavaRegex> = LazyLock::new(|| {
    regex(r"^(?:[\w.]*\.)?MediaType\.APPLICATION_(?:PROBLEM_)?JSON(?:_UTF8)?(?:_VALUE)?$")
});

fn json_type(argument: &str) -> bool {
    JSON_LITERAL.is_whole_match(argument) || JSON_CONSTANT.is_whole_match(argument)
}

/// Whether the body sets a JSON content type and no other content type.
pub(super) fn is_json(body: &SyntaxNode) -> bool {
    let mut calls = Vec::new();
    collect(body, &mut calls);
    let mut json = false;
    for call in calls {
        let Some(identifier) = identifier_of(Some(call)) else {
            continue;
        };
        let name = text(identifier);
        let arguments = arguments_of(call);
        if HEADER_CALLS.contains(&name.as_str())
            && arguments
                .first()
                .is_some_and(|a| text(a).eq_ignore_ascii_case("\"content-type\""))
        {
            return false;
        }
        if name == "setContentType" {
            if arguments.len() != 1 || !json_type(&text(arguments[0])) {
                return false;
            }
            json = true;
        }
    }
    json
}

/// Whether a call writes to the response body.
pub(super) fn writes_body(name: &str, qualifier: &str, receiver_type: Option<&str>) -> bool {
    WRITES.contains(&name)
        && (qualifier.ends_with(".getWriter()")
            || qualifier.ends_with(".getOutputStream()")
            || receiver_type.is_some_and(|t| BODY_TYPES.contains(&t)))
}
