//! The flow sites of one body, as `NodeFlowSites` finds them: calls, member reads and writes,
//! constructors, built strings and keyed reads, with the receiver type of their qualifier. Inner
//! sites come before the sites that contain them, and a nested function or class is not entered.

use super::accesses::CAPTURERS;
use super::content_types::content_types;
use super::declarations::literal_of;
use super::escaping::{EscapeTables, strip};
use super::shapes::{
    argument_values, concat_receiver, is_chain, is_member, is_new, is_parenthesized_list,
    literal_text, operands, parenthesized_values, plain_site, spans, substitutions, template_of,
    template_text, written_name,
};
use super::syntax::{SKIPPED, is_ternary};
use super::types::NodeTypes;
use crate::domain::syntax::{parts, text};
use std::collections::HashSet;
use ward_analysis_api::domain::ir::{FlowSite, FlowSiteKind, Span, SyntaxNode};
use super::{BINARY_PARTS, INDEXED_PARTS};

const TEST: &str = "<test>";
const KEY: &str = "<key>";
/// The name of a write whose key is an expression: `a[key] = value`.
const DYNAMIC: &str = "<dynamic>";
/// The name of the site of an argument that is an object or array literal, which no markup is.
const STRUCTURED: &str = "<structured>";
/// The name of the site of an argument that is an object literal with a `root` option.
const ROOTED: &str = "<rooted>";
/// The name of the site of a string that starts with a fixed path, such as `/user/` plus a value.
const FIXED_PATH: &str = "<fixed-path>";
/// The name of the site of an expression that replaces every markup character by its entity.
const ESCAPED_MARKUP: &str = "<escaped-markup>";

/// Whether a call argument is an object or an array literal, a whole request member that holds an
/// object (`req.params`, `req.query`), or the array a `.map(...)` call returns.
fn is_structured(argument: &SyntaxNode) -> bool {
    let inner = parts(argument);
    inner.len() == 1 && (literal_of(inner[0]).is_some() || is_object_member(inner[0]) || is_mapped(inner[0]))
}

/// Whether a call argument is an object literal with a `root` key, the option that confines a file
/// lookup to one directory.
fn has_root_option(argument: &SyntaxNode) -> bool {
    let inner = parts(argument);
    inner.len() == 1
        && literal_of(inner[0]).is_some_and(|literal| {
            literal.children.iter().any(|property| {
                property.kind == "propertyAssignment"
                    && property.children.first().is_some_and(|name| name.kind == "propertyName" && text(name) == "root")
            })
        })
}

/// Whether `text` starts a path on the same site: a slash and a second character that is no slash or
/// backslash (a lone `/` could become `//host` once a value follows).
fn starts_with_path(text: &str) -> bool {
    let mut chars = text.chars();
    chars.next() == Some('/') && chars.next().is_some_and(|second| second != '/' && second != '\\')
}

/// The first two characters of a template literal, as far as no substitution comes first.
fn template_start(template: &SyntaxNode) -> String {
    template
        .children
        .iter()
        .filter(|atom| atom.kind == "templateStringAtom")
        .map_while(|atom| (!atom.children.iter().any(|child| child.kind == "singleExpression")).then(|| text(atom)))
        .take(2)
        .collect()
}

fn is_object_member(value: &SyntaxNode) -> bool {
    let inner = parts(value);
    is_member(&inner)
        && matches!(text(inner[0]).as_str(), "req" | "request")
        && matches!(text(inner[inner.len() - 1]).as_str(), "params" | "query" | "headers" | "cookies")
}

fn is_mapped(value: &SyntaxNode) -> bool {
    let inner = parts(value);
    if inner.len() != 2 || inner[1].kind != "arguments" {
        return false;
    }
    let callee = parts(inner[0]);
    is_member(&callee) && text(callee[callee.len() - 1]) == "map"
}

/// The identity of a node of the tree, which the lowering skips once it lowered it apart.
pub(super) fn identity(node: &SyntaxNode) -> usize {
    std::ptr::from_ref(node) as usize
}

/// Whether `node` is an object-literal method (`{ name(a) { ... } }`), whose body is a function of
/// its own, like an arrow function, and adds no site to the statement around it.
fn is_method_shorthand(node: &SyntaxNode) -> bool {
    node.kind == "propertyAssignment" && node.children.iter().any(|child| child.kind == "functionBody")
}

/// One walk for the sites of one statement.
pub(super) struct SiteWalk<'a> {
    types: &'a mut NodeTypes,
    skipped: &'a HashSet<usize>,
    escapes: &'a EscapeTables,
    /// The expressions that a member is read from or called on: what comes of them may no longer
    /// be escaped.
    objects: HashSet<usize>,
    found: Vec<FlowSite>,
}

impl<'a> SiteWalk<'a> {
    /// The sites of `node`, whose declarations add to `types`.
    pub(super) fn of(
        node: &SyntaxNode,
        types: &'a mut NodeTypes,
        skipped: &'a HashSet<usize>,
        escapes: &'a EscapeTables,
    ) -> Vec<FlowSite> {
        let mut walk = Self {
            types,
            skipped,
            escapes,
            objects: HashSet::new(),
            found: Vec::new(),
        };
        walk.walk(node);
        walk.found
    }

    fn walk(&mut self, node: &SyntaxNode) {
        if self.skipped.contains(&identity(node))
            || CAPTURERS.contains(&node.kind.as_str())
            || SKIPPED.contains(&node.kind.as_str())
            || is_method_shorthand(node)
        {
            return;
        }
        if node.kind == "singleExpression" {
            self.expression(node);
        } else {
            self.children(node);
            if node.kind == "variableDeclaration" {
                self.types.declare_variable(node);
            }
        }
    }

    fn children(&mut self, node: &SyntaxNode) {
        for child in &node.children {
            self.walk(child);
        }
    }

    fn expression(&mut self, node: &SyntaxNode) {
        let inner = parts(node);
        if inner.len() == 2 && inner[1].kind == "arguments" {
            self.call(inner[0], &argument_values(inner[1]));
            self.escaped(node);
        } else if inner.len() == 2 && is_parenthesized_list(inner[1]) {
            self.call(inner[0], &parenthesized_values(inner[1]));
            self.escaped(node);
        } else if is_member(&inner) {
            self.objects.insert(identity(strip(inner[0])));
            if !self.types.is_rewritten_param(&text(inner[0]), &text(inner[inner.len() - 1]), node.span) {
                self.walk(inner[0]);
            }
            let site = self.site_of(FlowSiteKind::MemberRead, node, &inner, &[]);
            self.found.push(site);
        } else if let Some(template) = template_of(node) {
            self.template(node, template);
        } else if is_chain(&inner) {
            self.concatenation(node);
        } else if is_new(&inner) {
            self.children(node);
            let site = self.constructor(node, &inner);
            self.found.push(site);
        } else {
            self.other(node, &inner);
        }
    }

    fn other(&mut self, node: &SyntaxNode, inner: &[&SyntaxNode]) {
        if is_runtime_slot(inner) {
            return;
        }
        self.children(node);
        if is_ternary(node) {
            let site = plain_site(FlowSiteKind::Call, TEST, "", vec![inner[0].span], node.span);
            self.found.push(site);
        }
        if let Some(site) = self.index(node, inner) {
            self.found.push(site);
        }
        if let Some(site) = self.write_of(node, inner) {
            if site.name == DYNAMIC {
                self.drop_key_read(inner[0]);
            }
            self.found.push(site);
        }
    }
}

/// Calls and constructors.
impl<'a> SiteWalk<'a> {
    /// The key of a dynamic write is not a lookup: the `<test>` or `<key>` site that the target `a[key]` gave it
    /// would drop the key's taint before the write sink reads it.
    fn drop_key_read(&mut self, target: &SyntaxNode) {
        self.found.retain(|site| !(site.kind == FlowSiteKind::Call && (site.name == TEST || site.name == KEY) && site.span == target.span));
    }

    fn constructor(&self, node: &SyntaxNode, inner: &[&SyntaxNode]) -> FlowSite {
        let qualifier = text(inner[1]);
        FlowSite {
            kind: FlowSiteKind::Call,
            name: "<init>".into(),
            receiver_type: self.types.receiver_type(&qualifier).map(Into::into),
            qualifier: qualifier.into(),
            annotations: Default::default(),
            arguments: spans(&argument_values(inner[2])).into(),
            span: node.span,
        }
    }

    fn call(&mut self, callee: &SyntaxNode, values: &[&SyntaxNode]) {
        let callee_parts = parts(callee);
        if let Some(receiver) = concat_receiver(&callee_parts) {
            let mut all = vec![receiver];
            all.extend_from_slice(values);
            self.string_build(callee.span, &all);
            return;
        }
        let member = is_member(&callee_parts);
        if member {
            self.objects.insert(identity(strip(callee_parts[0])));
            self.walk(callee_parts[0]);
        }
        for value in values {
            self.walk(value);
            if is_structured(value) {
                self.found.push(plain_site(FlowSiteKind::Literal, STRUCTURED, "", Vec::new(), value.span));
            }
            if has_root_option(value) {
                self.found.push(plain_site(FlowSiteKind::Literal, ROOTED, "", Vec::new(), value.span));
            }
        }
        if member {
            let site = self.site_of(FlowSiteKind::Call, callee, &callee_parts, values);
            self.found.push(site);
            if let Some(site) = self.map_get(&callee_parts, values) {
                self.found.push(site);
            }
            self.found
                .extend(content_types(callee, &callee_parts, values));
        } else {
            let written = text(callee);
            self.found.push(FlowSite {
                kind: FlowSiteKind::Call,
                name: self.types.callee_name(&written).into(),
                qualifier: Default::default(),
                receiver_type: self.types.callee_receiver(&written).map(Into::into),
                annotations: Default::default(),
                arguments: spans(values).into(),
                span: callee.span,
            });
        }
    }

    /// Marks `call` when it escapes markup and nothing is read from or called on its result.
    fn escaped(&mut self, call: &SyntaxNode) {
        if !self.objects.contains(&identity(call)) && self.escapes.proves(call) {
            self.found.push(plain_site(FlowSiteKind::Call, ESCAPED_MARKUP, "", vec![call.span], call.span));
        }
    }

    /// The key of `map.get(key)` on a name declared as a `Map`.
    fn map_get(&self, callee: &[&SyntaxNode], values: &[&SyntaxNode]) -> Option<FlowSite> {
        let get = text(callee[callee.len() - 1]) == "get";
        if !get || values.len() != 1 || !self.types.is_map(&text(callee[0])) {
            return None;
        }
        Some(key_test(values[0].span, values[0].span))
    }

    fn site_of(
        &self,
        kind: FlowSiteKind,
        node: &SyntaxNode,
        inner: &[&SyntaxNode],
        values: &[&SyntaxNode],
    ) -> FlowSite {
        let qualifier = text(inner[0]);
        FlowSite {
            kind,
            name: text(inner[inner.len() - 1]).into(),
            receiver_type: self.types.receiver_type(&qualifier).map(Into::into),
            qualifier: qualifier.into(),
            annotations: Default::default(),
            arguments: spans(values).into(),
            span: node.span,
        }
    }
}

/// Index writes and string building.
impl<'a> SiteWalk<'a> {
    /// The key of `a[key]`: a `<test>` when `a` is not a parameter, else a `<key>`, which only
    /// the rules that read a key as a position drop (a parameter may hold values of the caller).
    fn index(&self, node: &SyntaxNode, inner: &[&SyntaxNode]) -> Option<FlowSite> {
        if inner.len() != INDEXED_PARTS || text(inner[1]) != "[" || text(inner[3]) != "]" {
            return None;
        }
        let name = if self.types.is_parameter(&text(inner[0])) { KEY } else { TEST };
        Some(plain_site(FlowSiteKind::Call, name, "", vec![inner[2].span], node.span))
    }

    fn write_of(&self, node: &SyntaxNode, inner: &[&SyntaxNode]) -> Option<FlowSite> {
        if inner.len() != BINARY_PARTS || !matches!(text(inner[1]).as_str(), "=" | "+=") {
            return None;
        }
        let target = parts(inner[0]);
        let qualifier = text(target[0]);
        // The value comes first, as for every write; the key of a dynamic write is the second.
        let (name, arguments) = match written_name(&target) {
            Some(name) => (name, spans(&[inner[2]])),
            None if is_index(&target) => (DYNAMIC.to_owned(), spans(&[inner[2], target[2]])),
            None => return None,
        };
        Some(FlowSite {
            kind: FlowSiteKind::MemberWrite,
            name: name.into(),
            receiver_type: self.types.receiver_type(&qualifier).map(Into::into),
            qualifier: qualifier.into(),
            annotations: Default::default(),
            arguments: arguments.into(),
            span: node.span,
        })
    }

    fn concatenation(&mut self, node: &SyntaxNode) {
        let all = operands(node);
        if all.iter().any(|operand| literal_text(operand).is_some()) {
            self.string_build(node.span, &all);
        } else {
            self.children(node);
        }
    }

    fn template(&mut self, node: &SyntaxNode, template: &SyntaxNode) {
        let values = substitutions(template);
        if values.is_empty() {
            self.children(node);
            return;
        }
        for value in &values {
            self.walk(value);
        }
        if starts_with_path(&template_start(template)) {
            self.found.push(plain_site(FlowSiteKind::Literal, FIXED_PATH, "", Vec::new(), node.span));
        }
        let site = plain_site(
            FlowSiteKind::StringBuild,
            template_text(template),
            "",
            spans(&values),
            node.span,
        );
        self.found.push(site);
    }

    fn string_build(&mut self, span: Span, all: &[&SyntaxNode]) {
        let mut built = String::new();
        let mut values = Vec::new();
        for operand in all {
            match literal_text(operand) {
                Some(literal) => built.push_str(&literal),
                None => values.push(*operand),
            }
        }
        for value in &values {
            self.walk(value);
        }
        if all.first().and_then(|first| literal_text(first)).is_some_and(|first| starts_with_path(&first)) {
            self.found.push(plain_site(FlowSiteKind::Literal, FIXED_PATH, "", Vec::new(), span));
        }
        let site = plain_site(FlowSiteKind::StringBuild, built, "", spans(&values), span);
        self.found.push(site);
    }
}

fn key_test(key: Span, whole: Span) -> FlowSite {
    plain_site(FlowSiteKind::Call, TEST, "", vec![key], whole)
}

/// Whether the expression reads `process.argv[0]` or `process.argv[1]`: the path of the node binary
/// and of the running script, which the runtime sets and a caller does not choose.
fn is_runtime_slot(inner: &[&SyntaxNode]) -> bool {
    inner.len() == INDEXED_PARTS
        && text(inner[1]) == "["
        && text(inner[3]) == "]"
        && text(inner[0]) == "process.argv"
        && matches!(text(inner[2]).as_str(), "0" | "1")
}

/// Whether the parts are `a[key]`.
fn is_index(target: &[&SyntaxNode]) -> bool {
    target.len() == INDEXED_PARTS && text(target[1]) == "[" && text(target[3]) == "]"
}
