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

/// A store into a member or an element of another name. A member of a member of this object
/// (`this.other.f`) is a store into `other`'s `f`, not into this object's own `f`, so its qualifier
/// is the chain `this.other`.
pub(super) fn store_site(target: &SyntaxNode, value: &SyntaxNode, span: Span) -> Option<FlowSite> {
    let written = text(target);
    let found = STORE_TARGET.captures(&written)?;
    let nested = written.strip_prefix("this.").filter(|rest| !written.ends_with(']') && rest.contains('.'));
    let (qualifier, name) = match nested.and_then(|_| written.rsplit_once('.')) {
        Some((chain, member)) => (chain.to_owned(), member.to_owned()),
        None if written.ends_with(']') => (found.text(1).to_owned(), "[]".to_owned()),
        None => (found.text(1).to_owned(), written.rsplit('.').next().unwrap_or("").to_owned()),
    };
    Some(FlowSite {
        kind: FlowSiteKind::MemberWrite,
        name,
        qualifier,
        receiver_type: None,
        annotations: Vec::new(),
        arguments: vec![value.span],
        span,
    })
}
