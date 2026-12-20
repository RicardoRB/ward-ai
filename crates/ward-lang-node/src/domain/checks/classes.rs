//! The checks of class bodies: repeated members and private members nothing reads.

use std::collections::{BTreeMap, BTreeSet};
use std::ptr;
use ward_analysis_api::domain::ir::{SourceUnit, Span, SyntaxNode};
use ward_analysis_engine::domain::check::{RuleCheck, text};
use ward_analysis_engine::domain::rule::RuleMatch;

/// What a class member declares under its name.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum MemberKind {
    Method,
    Get,
    Set,
}

/// A named member of a class body.
struct Member {
    name: String,
    span: Span,
    is_static: bool,
    kind: MemberKind,
}

const NAME_DEPTH: usize = 3;

/// Reports a class member that repeats the name of an earlier one, except a getter and a setter
/// pair; `{value}` in the message is the name.
#[derive(Debug, Clone)]
pub struct DupeClassMembersCheck {
    message: String,
}

fn is_accessor(node: &SyntaxNode) -> bool {
    matches!(node.kind.as_str(), "getAccessor" | "setAccessor")
}

fn is_member(child: &SyntaxNode) -> bool {
    child.kind == "methodDefinition"
        || child.kind == "propertyMemberDeclaration"
        && (child.children.iter().any(is_accessor) || has_body(child))
}

fn has_body(member: &SyntaxNode) -> bool {
    member.children.iter().any(|c| c.kind == "callSignature")
        && member.children.iter().any(|c| text(c) == "{")
}

/// Whether the node has a `static` modifier, written directly or inside its `propertyMemberBase`
/// (where `public static async` keeps its modifiers).
fn is_static(node: &SyntaxNode) -> bool {
    node.children.iter().any(|child| {
        text(child) == "static"
            || child.kind == "propertyMemberBase" && child.children.iter().any(is_static_token)
    })
}

fn is_static_token(node: &SyntaxNode) -> bool {
    text(node) == "static" || node.children.iter().any(is_static_token)
}

fn name_of(node: &SyntaxNode, depth: usize) -> Option<&SyntaxNode> {
    if let Some(name) = node
        .children
        .iter()
        .find(|c| matches!(c.kind.as_str(), "classElementName" | "propertyName"))
    {
        return Some(name);
    }
    if depth == 0 {
        return None;
    }
    node.children
        .iter()
        .find_map(|child| name_of(child, depth - 1))
}

fn kind_of(method: &SyntaxNode) -> MemberKind {
    for child in &method.children {
        match child.kind.as_str() {
            "getter" | "getAccessor" => return MemberKind::Get,
            "setter" | "setAccessor" => return MemberKind::Set,
            _ => {}
        }
    }
    MemberKind::Method
}

fn unquote(name: &str) -> &str {
    let quoted = name.len() >= 2
        && (name.starts_with('\'') && name.ends_with('\'')
            || name.starts_with('"') && name.ends_with('"'));
    if quoted {
        &name[1..name.len() - 1]
    } else {
        name
    }
}

fn member(element: &SyntaxNode) -> Option<Member> {
    let method = element.children.iter().find(|child| is_member(child))?;
    let name = name_of(method, NAME_DEPTH)?;
    Some(Member {
        name: unquote(&text(name)).to_owned(),
        span: name.span,
        is_static: is_static(element) || is_static(method),
        kind: kind_of(method),
    })
}

fn repeats(seen: &BTreeSet<MemberKind>, kind: MemberKind) -> bool {
    if seen.is_empty() {
        return false;
    }
    seen.contains(&MemberKind::Method)
        || kind == MemberKind::Method
        || seen.contains(&kind)
        || seen.len() > 1
}

impl DupeClassMembersCheck {
    /// The check.
    #[must_use]
    pub const fn new(message: String) -> Self {
        Self { message }
    }

    fn collect(&self, node: &SyntaxNode, matches: &mut Vec<RuleMatch>) {
        for child in &node.children {
            self.collect(child, matches);
        }
        if node.children.iter().any(|c| c.kind == "classElement") {
            self.check_body(node, matches);
        }
    }

    fn check_body(&self, body: &SyntaxNode, matches: &mut Vec<RuleMatch>) {
        let mut seen: BTreeMap<String, BTreeSet<MemberKind>> = BTreeMap::new();
        let members = body
            .children
            .iter()
            .filter(|c| c.kind == "classElement")
            .filter_map(member);
        for member in members {
            let prefix = if member.is_static { "static " } else { "" };
            let kinds = seen.entry(format!("{prefix}{}", member.name)).or_default();
            if repeats(kinds, member.kind) {
                let message = self.message.replace("{value}", &member.name);
                matches.push(RuleMatch::at(member.span, message));
            }
            kinds.insert(member.kind);
        }
    }
}

impl RuleCheck for DupeClassMembersCheck {
    fn matches(&self, root: &SyntaxNode, _unit: &SourceUnit) -> Vec<RuleMatch> {
        let mut matches = Vec::new();
        self.collect(root, &mut matches);
        matches
    }
}

/// Reports a private member `#name` of a class that nothing in the class reads; writing it does
/// not count as a use.
#[derive(Debug, Clone, Copy, Default)]
pub struct UnusedPrivateMembersCheck;

const ACCESS: &str = "singleExpression";

/// The declarations and reads of the private names of one class.
#[derive(Default)]
struct PrivateNames<'t> {
    declared: BTreeMap<String, &'t SyntaxNode>,
    read: BTreeSet<String>,
}

fn access_name(access: &SyntaxNode) -> Option<String> {
    let children = &access.children;
    (0..children.len().saturating_sub(1))
        .find(|i| children[*i].children.is_empty() && text(&children[*i]) == "#")
        .map(|i| text(&children[i + 1]))
}

fn nearest_access<'t>(ancestors: &[&'t SyntaxNode]) -> Option<&'t SyntaxNode> {
    for ancestor in ancestors.iter().rev().skip(1) {
        if ancestor.kind == "classElement" {
            return None;
        }
        if ancestor.kind == ACCESS {
            return Some(ancestor);
        }
    }
    None
}

fn is_write_only(access: &SyntaxNode, ancestors: &[&SyntaxNode]) -> bool {
    let Some(index) = ancestors.iter().rposition(|a| ptr::eq(*a, access)) else {
        return false;
    };
    if index == 0 || ancestors[index - 1].kind != ACCESS {
        return false;
    }
    let parts = &ancestors[index - 1].children;
    let is = |node: &SyntaxNode| ptr::eq(node, access);
    let update = |node: &SyntaxNode| matches!(text(node).as_str(), "++" | "--");
    match parts.len() {
        3 => is(&parts[0]) && text(&parts[1]) == "=",
        2 => {
            is_statement(ancestors, index - 1)
                && (is(&parts[0]) && update(&parts[1]) || is(&parts[1]) && update(&parts[0]))
        }
        _ => false,
    }
}

fn is_statement(ancestors: &[&SyntaxNode], index: usize) -> bool {
    index >= 2
        && ancestors[index - 1].kind == "expressionSequence"
        && ancestors[index - 1].children.len() == 1
        && ancestors[index - 2].kind == "expressionStatement"
}

impl<'t> PrivateNames<'t> {
    fn scan(&mut self, node: &'t SyntaxNode, ancestors: &mut Vec<&'t SyntaxNode>) {
        ancestors.push(node);
        if node.kind == "privateIdentifier" {
            self.classify(node, ancestors);
        }
        if node.kind == ACCESS
            && let Some(name) = access_name(node)
        {
            self.read_unless_written(name, node, ancestors);
        }
        for child in &node.children {
            self.scan(child, ancestors);
        }
        ancestors.pop();
    }

    fn classify(&mut self, node: &'t SyntaxNode, ancestors: &[&'t SyntaxNode]) {
        let name = text(node).replace('#', "");
        match nearest_access(ancestors) {
            None => {
                self.declared.entry(name).or_insert(node);
            }
            Some(access) => self.read_unless_written(name, access, ancestors),
        }
    }

    fn read_unless_written(
        &mut self,
        name: String,
        access: &SyntaxNode,
        ancestors: &[&SyntaxNode],
    ) {
        if !is_write_only(access, ancestors) {
            self.read.insert(name);
        }
    }
}

impl UnusedPrivateMembersCheck {
    fn collect_classes(node: &SyntaxNode, matches: &mut Vec<RuleMatch>) {
        if matches!(node.kind.as_str(), "classDeclaration" | "classExpression") {
            Self::unused_in(node, matches);
        }
        for child in &node.children {
            Self::collect_classes(child, matches);
        }
    }

    fn unused_in(class: &SyntaxNode, matches: &mut Vec<RuleMatch>) {
        let mut names = PrivateNames::default();
        names.scan(class, &mut Vec::new());
        let mut found: Vec<RuleMatch> = names
            .declared
            .iter()
            .filter(|(name, _)| !names.read.contains(*name))
            .map(|(name, node)| {
                RuleMatch::at(node.span, format!("'#{name}' is defined but never used"))
            })
            .collect();
        found.sort_by_key(|found| found.span.map(|span| span.start_offset()));
        matches.extend(found);
    }
}

impl RuleCheck for UnusedPrivateMembersCheck {
    fn matches(&self, root: &SyntaxNode, _unit: &SourceUnit) -> Vec<RuleMatch> {
        let mut matches = Vec::new();
        Self::collect_classes(root, &mut matches);
        matches
    }
}
