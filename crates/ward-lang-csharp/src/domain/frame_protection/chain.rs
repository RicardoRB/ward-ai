//! A member chain such as `app.MapGroup("a").MapGet(x)` as its root and its links.

use crate::domain::syntax::{child, children, sole_descendant, text};
use ward_analysis_api::domain::ir::SyntaxNode;

/// One step of a chain.
pub enum Link<'a> {
    /// `.Name` or `.Name<T>`, with the type arguments.
    Member(String, Option<&'a SyntaxNode>),
    /// `(..)`, with its arguments.
    Call(Vec<&'a SyntaxNode>),
    /// `[..]`, with its arguments.
    Index(Vec<&'a SyntaxNode>),
}

/// The root of a chain and the links after it.
pub struct Chain<'a> {
    pub root: &'a SyntaxNode,
    pub links: Vec<Link<'a>>,
}

impl<'a> Chain<'a> {
    /// The chain of `node`, a `primary_expression` with more than one child.
    pub fn of(node: &'a SyntaxNode) -> Self {
        let mut chain = Chain { root: node, links: Vec::new() };
        if node.kind == "primary_expression" && node.children.len() >= 2 {
            let mut first = Chain::of_first(&node.children[0]);
            add_links(&node.children[1..], &mut first.links);
            chain = first;
        }
        chain
    }

    fn of_first(node: &'a SyntaxNode) -> Self {
        if node.kind == "primary_expression" && node.children.len() >= 2 {
            return Chain::of(node);
        }
        let mut root = node;
        while root.kind == "primary_expression" && root.children.len() == 1 {
            root = &root.children[0];
        }
        Chain { root, links: Vec::new() }
    }

    /// The name the chain starts from: a simple name, or `this`.
    pub fn root_name(&self) -> Option<String> {
        match self.root.kind.as_str() {
            "simple_name" => child(self.root, "identifier").map(text),
            "this_access" => Some("this".to_owned()),
            _ => None,
        }
    }

    /// The name of the method the call at link `at` calls: the member before it, or the root.
    pub fn called(&self, at: usize) -> Option<String> {
        match at.checked_sub(1) {
            None => self.root_name(),
            Some(before) => match &self.links[before] {
                Link::Member(name, _) => Some(name.clone()),
                _ => None,
            },
        }
    }

    /// Every method the chain calls, with the place of the call among the links.
    pub fn calls(&self) -> impl Iterator<Item = (usize, String, &[&'a SyntaxNode])> {
        self.links.iter().enumerate().filter_map(|(at, link)| match link {
            Link::Call(arguments) => Some((at, self.called(at)?, arguments.as_slice())),
            _ => None,
        })
    }

    /// Whether a member of the chain, or its root, is `name`.
    pub fn names(&self, name: &str) -> bool {
        self.root_name().as_deref() == Some(name) || self.links.iter().any(|link| matches!(link, Link::Member(member, _) if member == name))
    }
}

fn add_links<'a>(parts: &'a [SyntaxNode], links: &mut Vec<Link<'a>>) {
    let mut next = 0;
    while next < parts.len() {
        let part = &parts[next];
        match part.kind.as_str() {
            "identifier" => links.push(Link::Member(text(part), parts.get(next + 1).filter(|p| p.kind == "type_argument_list"))),
            "dependent_access" => add_links(&part.children, links),
            _ => add_bracket(part, parts.get(next + 1), links),
        }
        next += 1;
    }
}

/// `(` and `[` open a call or an index, whose arguments follow.
fn add_bracket<'a>(open: &'a SyntaxNode, after: Option<&'a SyntaxNode>, links: &mut Vec<Link<'a>>) {
    let arguments = || after.filter(|p| p.kind == "argument_list").map(|list| children(list, "argument").collect()).unwrap_or_default();
    match open.fields.get("text").map(String::as_str) {
        Some("(") => links.push(Link::Call(arguments())),
        Some("[") => links.push(Link::Index(arguments())),
        _ => {}
    }
}

/// The chain that is all of `expression`, if it is one: `a.B(c)`, not `a.B(c) + 1`.
pub fn sole_chain(expression: &SyntaxNode) -> Option<Chain<'_>> {
    let primary = sole_descendant(expression, "primary_expression")?;
    Some(if primary.children.len() >= 2 { Chain::of(primary) } else { Chain::of_first(primary) })
}

/// The last name of a written type: `Page` of `Acme.Page<T>`.
pub fn type_name(written: &SyntaxNode) -> Option<String> {
    if written.kind == "namespace_or_type_name" {
        return children(written, "identifier").last().map(text);
    }
    written.children.iter().find_map(type_name)
}
