//! The call sites of a lowered node: a call of a path, a method call and a macro call, with the
//! receiver type the source states, for the taint analysis. A macro is a call named with its `!`
//! (`warn!` in `log::warn!`), whose arguments are its parsed expressions (the macros of std) or the
//! groups of tokens between its top-level commas.
use super::accesses::{Lowered, contains};
use super::body::offsets;
use super::build_scripts::reads_cargo_variable;
use super::escaped::Marks;
use super::outcomes;
use super::paths::Scope;
use super::results::Variables;
use crate::domain::trees::{child, children, find, is_token, name, text};
use std::collections::HashMap;
use std::rc::Rc;
use ward_analysis_api::domain::ir::{FlowSite, FlowSiteKind, FlowSites, Span, SyntaxNode, DECLARED_IN, DECLARED_IN_SELF, ON_VALUE};

const OTHER_BODIES: [&str; 8] = [
    "function_",
    "structStruct",
    "tupleStruct",
    "enumeration",
    "union_",
    "trait_",
    "inherentImpl",
    "traitImpl",
];
const MIN_PARTS: usize = 3;

pub(super) struct RustFlowSites {
    pub(super) types: HashMap<String, String>,
    pub(super) lowered: Lowered,
    /// Whether the body is in a build script, where the variables Cargo sets are not input.
    pub(super) build_script: bool,
    /// The calls kept in a variable of whose result one half is all that is taken.
    pub(super) stored: Vec<(Span, &'static str)>,
    /// The variables of the body.
    pub(super) variables: Rc<Variables>,
    /// What the paths of the body name.
    pub(super) calls: Rc<Scope>,
    /// The types that the fields and statics of the file are declared of, by name.
    pub(super) fields: Rc<HashMap<String, Vec<String>>>,
    /// The values that each macro call of the file writes escaped.
    pub(super) escaped: Rc<Marks>,
}

impl FlowSites for RustFlowSites {
    fn of(&self, node: &SyntaxNode) -> Vec<FlowSite> {
        let mut found = Vec::new();
        self.walk(node, &mut found);
        outcomes::mark_taken_values(node, &self.stored, &mut found);
        found
    }
}

impl RustFlowSites {
    /// The marks of what `node` passes on to the caller: the error of a `value?` and the value of
    /// a `return`.
    fn marks(&self, node: &SyntaxNode) -> Vec<FlowSite> {
        match node.children.as_slice() {
            [value, mark] if is_token(mark, "'?'") => self.variables.passed_on(value),
            [keyword, value] if is_token(keyword, "'return'") => self.variables.marks(value),
            _ => Vec::new(),
        }
    }

    fn walk(&self, node: &SyntaxNode, found: &mut Vec<FlowSite>) {
        if OTHER_BODIES.contains(&node.kind.as_str())
            || self.lowered.borrow().iter().any(|s| contains(*s, node.span))
        {
            return;
        }
        node.children.iter().for_each(|c| self.walk(c, found));
        if node.kind == "expression" {
            found.extend(self.sites(node));
            found.extend(self.marks(node));
        } else if matches!(node.kind.as_str(), "macroInvocation" | "macroInvocationSemi") {
            found.extend(macro_call(node));
            found.extend(self.escaped.get(&offsets(node)).cloned());
        }
    }

    fn sites(&self, node: &SyntaxNode) -> Vec<FlowSite> {
        let parts = &node.children;
        if parts.len() < MIN_PARTS || parts[0].kind != "expression" {
            return Vec::new();
        }
        if is_token(&parts[1], "'('") {
            if self.build_script && reads_cargo_variable(node) {
                return Vec::new();
            }
            let written = function_call(node, parts);
            let module = written.receiver_type.is_none();
            let named = self.in_crate(written, &parts[0]);
            let owner = if module { named.receiver_type.as_deref().map(str::to_owned) } else { self.path_type(&named) };
            return vec![self.declared_in(named, owner)];
        }
        let method = parts.len() > MIN_PARTS
            && is_token(&parts[1], "'.'")
            && parts[2].kind == "pathExprSegment"
            && is_token(&parts[3], "'('");
        if method { self.method_call(node, parts) } else { Vec::new() }
    }

    /// `site`, when its path names a free function of the crate, with that function's module as its
    /// receiver and its real name.
    fn in_crate(&self, mut site: FlowSite, callee: &SyntaxNode) -> FlowSite {
        if site.receiver_type.is_none()
            && let Some((owner, called)) = self.calls.called(&without_generics(&text(callee)))
        {
            site.receiver_type = Some(owner.into());
            site.name = called.into();
        }
        site
    }

    /// The type of the project that the path of a call names before the function.
    fn path_type(&self, site: &FlowSite) -> Option<String> {
        let segments: Vec<&str> = site.qualifier.split("::").collect();
        let (name, prefix) = segments.split_last()?;
        if *name == "Self" {
            return Some(DECLARED_IN_SELF.to_owned());
        }
        self.calls.type_of_path(prefix, name)
    }

    /// `site` with where the project may declare what it calls: `named`, the type or module of the
    /// project it names, the module of a function of the file called bare, or for a `self.` method
    /// the enclosing type.
    fn declared_in(&self, mut site: FlowSite, named: Option<String>) -> FlowSite {
        if !self.calls.knows_project() {
            return site;
        }
        let named = match named {
            Some(named) => Some(named),
            None if site.receiver_type.is_some() => None,
            None if site.qualifier == "this" => Some(DECLARED_IN_SELF.to_owned()),
            None if site.qualifier.is_empty() => self.calls.declaring(&site.name),
            None => None,
        };
        site.annotations.extend(named.map(|named| format!("{DECLARED_IN}{named}").into()));
        site
    }

    /// The marks of a call on the value `written`, whose type is not known: the types that the
    /// fields and statics of that name are declared of.
    fn on_value(&self, written: &str) -> Vec<String> {
        let name = written.strip_prefix("self.").unwrap_or(written);
        let declared = self.fields.get(name).map_or(&[][..], Vec::as_slice);
        let none = declared.is_empty().then(String::new);
        declared.iter().chain(&none).map(|type_| format!("{ON_VALUE}{type_}")).collect()
    }

    fn method_call(&self, node: &SyntaxNode, parts: &[SyntaxNode]) -> Vec<FlowSite> {
        let receiver = text(&parts[0]);
        let method = find(&parts[2], "identifier").map(name).unwrap_or_default();
        let qualifier = if receiver == "self" { "this".to_owned() } else { receiver };
        let receiver_type = receiver_type(&parts[0], &self.types);
        let site = |kind, arguments| FlowSite {
            kind,
            name: method.clone().into(),
            qualifier: qualifier.clone().into(),
            receiver_type: receiver_type.clone().map(Into::into),
            annotations: Default::default(),
            arguments,
            span: node.span,
        };
        let owner = receiver_type.as_deref().and_then(|named| self.calls.type_of_value(named));
        let mut call = site(FlowSiteKind::Call, arguments(node).into());
        if receiver_type.is_none() && qualifier != "this" && self.calls.knows_project() {
            call.annotations.extend(self.on_value(&qualifier).into_iter().map(Into::into));
        }
        vec![
            self.declared_in(call, owner),
            site(FlowSiteKind::MemberRead, vec![parts[0].span].into()),
        ]
    }
}

fn macro_call(node: &SyntaxNode) -> Option<FlowSite> {
    let path = text(child(node, "simplePath")?);
    let (qualifier, called) = path.rsplit_once("::").unwrap_or(("", &path));
    Some(FlowSite {
        kind: FlowSiteKind::Call,
        name: format!("{called}!").into(),
        qualifier: qualifier.into(),
        receiver_type: None,
        annotations: Default::default(),
        arguments: macro_arguments(child(node, "delimTokenTree").unwrap_or(node)).into(),
        span: node.span,
    })
}

/// The expressions of a macro that Ward parses, else the tokens between its top-level commas.
fn macro_arguments(inside: &SyntaxNode) -> Vec<Span> {
    let parsed: Vec<Span> = children(inside, "expression").map(|e| e.span).collect();
    if !parsed.is_empty() {
        return parsed;
    }
    let mut groups: Vec<Span> = Vec::new();
    let mut group: Option<Span> = None;
    for unit in children(inside, "tokenTree").flat_map(|tree| tree.children.iter()) {
        if text(unit) == "," {
            groups.extend(group.take());
        } else {
            group = Some(group.map_or(unit.span, |open| joined(open, unit.span)));
        }
    }
    groups.extend(group);
    groups
}

pub(super) fn joined(from: Span, to: Span) -> Span {
    Span::new(
        from.start_line(),
        from.start_column(),
        to.end_line(),
        to.end_column(),
        from.start_offset(),
        to.end_offset(),
    )
    .unwrap_or(from)
}

fn function_call(node: &SyntaxNode, parts: &[SyntaxNode]) -> FlowSite {
    let callee = without_generics(&text(&parts[0]));
    let (qualifier, called) = callee.rsplit_once("::").unwrap_or(("", &callee));
    FlowSite {
        kind: FlowSiteKind::Call,
        name: called.into(),
        qualifier: qualifier.into(),
        receiver_type: callee_type(&callee).map(Into::into),
        annotations: Default::default(),
        arguments: arguments(node).into(),
        span: node.span,
    }
}

fn arguments(node: &SyntaxNode) -> Vec<Span> {
    child(node, "callParams").map_or_else(Vec::new, |params| {
        children(params, "expression").map(|e| e.span).collect()
    })
}

/// The types that the fields, statics and constants of the file are declared of, by name.
pub(super) fn field_types(tree: &SyntaxNode) -> HashMap<String, Vec<String>> {
    let mut types = HashMap::new();
    collect_fields(tree, &mut types);
    types
}

fn collect_fields(node: &SyntaxNode, types: &mut HashMap<String, Vec<String>>) {
    if matches!(node.kind.as_str(), "structField" | "staticItem" | "constantItem")
        && let (Some(identifier), Some(found)) = (child(node, "identifier"), declared(node))
    {
        types.entry(name(identifier)).or_default().push(found);
    }
    node.children.iter().for_each(|c| collect_fields(c, types));
}

/// The type of each local of a body whose type the source states, or that a constructor call of a
/// type creates.
pub(super) fn locals(parameters: Option<&SyntaxNode>, body: &SyntaxNode) -> HashMap<String, String> {
    let mut types = HashMap::new();
    if let Some(parameters) = parameters {
        collect(parameters, &mut types);
    }
    collect(body, &mut types);
    types
}

fn collect(node: &SyntaxNode, types: &mut HashMap<String, String>) {
    match node.kind.as_str() {
        "letStatement" => bind(node, types, child(node, "patternNoTopAlt")),
        "functionParamPattern" => bind(node, types, child(node, "pattern")),
        _ => {}
    }
    node.children.iter().for_each(|c| collect(c, types));
}

fn bind(node: &SyntaxNode, types: &mut HashMap<String, String>, pattern: Option<&SyntaxNode>) {
    let Some(identifier) = pattern.and_then(|p| find(p, "identifier")) else {
        return;
    };
    if let Some(found) = declared(node).or_else(|| created(node, types)) {
        types.insert(name(identifier), found);
    }
}

fn declared(node: &SyntaxNode) -> Option<String> {
    let segment = find(child(node, "type_")?, "typePathSegment")?;
    find(segment, "identifier").map(name)
}

fn created(node: &SyntaxNode, types: &HashMap<String, String>) -> Option<String> {
    let parts = &node.children;
    let at = parts.iter().position(|p| is_token(p, "'='"))?;
    receiver_type(parts.get(at + 1)?, types)
}

/// The type of the receiver `expression`, when the source states it.
fn receiver_type(expression: &SyntaxNode, types: &HashMap<String, String>) -> Option<String> {
    let parts = &expression.children;
    if expression.kind != "expression" {
        return None;
    }
    let first = parts.first()?;
    if first.kind == "expression" && parts.len() > 1 {
        if is_token(&parts[1], "'('") {
            return callee_type(&text(first));
        }
        let method = is_token(&parts[1], "'.'")
            && parts.len() > 2
            && parts[2].kind == "pathExprSegment";
        let unwrap = is_token(&parts[1], "'?'");
        return if method || unwrap { receiver_type(first, types) } else { None };
    }
    if first.kind == "pathExpression" {
        types.get(&text(first)).cloned()
    } else {
        None
    }
}

/// The type a call of `callee` names: its segment before the last, when it starts upper-case.
fn callee_type(callee: &str) -> Option<String> {
    let stripped = without_generics(callee);
    let mut segments: Vec<&str> = stripped.split("::").collect();
    // Java's `split` drops the empty strings at the end.
    while segments.last().is_some_and(|s| s.is_empty()) {
        segments.pop();
    }
    let ty = segments.len().checked_sub(2).map(|at| segments[at])?;
    ty.chars().next().is_some_and(char::is_uppercase).then(|| ty.to_owned())
}

/// `text` without its innermost `<..>` groups, as Java's `replaceAll("<[^<>]*>", "")` removes them.
fn without_generics(text: &str) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some(open) = rest.find('<') {
        out.push_str(&rest[..open]);
        let after = &rest[open + 1..];
        match after.find(['<', '>']) {
            Some(at) if after[at..].starts_with('>') => rest = &after[at + 1..],
            _ => {
                out.push('<');
                rest = after;
            }
        }
    }
    out.push_str(rest);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn drops_only_the_innermost_generic_groups() {
        assert_eq!(without_generics("Vec::<u8>::new"), "Vec::::new");
        assert_eq!(without_generics("a::<Vec<u8>>::b"), "a::<Vec>::b");
        assert_eq!(without_generics("a<b"), "a<b");
        assert_eq!(callee_type("Command::new"), Some("Command".to_owned()));
        assert_eq!(callee_type("std::fs::read"), None);
        assert_eq!(callee_type("Path::"), None);
    }
}
