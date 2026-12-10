//! Small site builders: literals, stores and the formal parameters under a node.

use super::syntax::text;
use std::sync::LazyLock;
use ward_analysis_api::domain::ir::{FlowSite, FlowSiteKind, Span, SyntaxNode};
use ward_analysis_engine::domain::regex::JavaRegex;

fn regex(source: &str) -> JavaRegex {
    JavaRegex::new(source).unwrap_or_else(|error| panic!("invalid built-in pattern: {error}"))
}

static WHOLE_LITERAL: LazyLock<JavaRegex> = LazyLock::new(|| {
    regex(r#"^"((?:[^"\\]|\\.)*+)"(?:\.(?:getBytes|toCharArray)\((?:[^()]|\([^()]*\))*+\))?$"#)
});
static STORE_TARGET: LazyLock<JavaRegex> = LazyLock::new(|| regex(r"^([A-Za-z_$][\w$]*)[.\[].*$"));

pub(super) fn formals_in<'a>(node: &'a SyntaxNode, found: &mut Vec<&'a SyntaxNode>) {
    for child in &node.children {
        if child.kind == "formalParameter" {
            found.push(child);
        } else {
            formals_in(child, found);
        }
    }
}

/// A string literal assigned or passed as a value: its content, and the role it plays.
pub(super) fn literal_site(value: &SyntaxNode, role: &str) -> Option<FlowSite> {
    let found = WHOLE_LITERAL.captures(&text(value))?;
    Some(FlowSite {
        kind: FlowSiteKind::Literal,
        name: found.text(1).to_owned(),
        qualifier: role.to_owned(),
        receiver_type: None,
        annotations: Vec::new(),
        arguments: Vec::new(),
        span: value.span,
    })
}

/// A store into a member or an element of another name.
pub(super) fn store_site(target: &SyntaxNode, value: &SyntaxNode, span: Span) -> Option<FlowSite> {
    let written = text(target);
    let found = STORE_TARGET.captures(&written)?;
    let name = if written.ends_with(']') {
        "[]".to_owned()
    } else {
        written.rsplit('.').next().unwrap_or("").to_owned()
    };
    Some(FlowSite {
        kind: FlowSiteKind::MemberWrite,
        name,
        qualifier: found.text(1).to_owned(),
        receiver_type: None,
        annotations: Vec::new(),
        arguments: vec![value.span],
        span,
    })
}
