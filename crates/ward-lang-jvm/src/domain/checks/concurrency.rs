//! Checks on locks: lazy static initialization and `wait` calls.
use ward_analysis_engine::domain::regex::Builtin;
use super::jnodes::{field_names, holder_modifiers, kid, kids, members_of};
use super::support::{FindBoxed, Hit, all_descendants};
use std::collections::BTreeSet;
use std::sync::LazyLock;
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::{text, visits};

const STATEMENT: &str = "statement";
const EXPRESSION: &str = "expression";
const PRIMITIVES: [&str; 8] = [
    "int", "long", "short", "byte", "char", "boolean", "float", "double",
];
const BRANCHES: [&str; 5] = ["'if'", "'while'", "'for'", "'do'", "'switch'"];
const STOPS: [&str; 4] = [
    "methodDeclaration",
    "constructorDeclaration",
    "lambdaExpression",
    "classBody",
];
const MAX_ARGUMENTS: usize = 2;

fn regex(source: &str) -> Builtin {
    Builtin::new(source)
}

fn first_is(node: &SyntaxNode, kind: &str) -> bool {
    node.children.first().is_some_and(|c| c.kind == kind)
}

// ---- lazy-static-init ----

/// Which of the two lazy-initialization bugs is reported.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LazyMode {
    /// The object is only stored.
    StoreOnly,
    /// The object is used after it is stored.
    StoreThenUpdate,
}

impl LazyMode {
    /// The mode a rule names.
    pub fn named(name: &str) -> Option<Self> {
        match name {
            "store-only" => Some(Self::StoreOnly),
            "store-then-update" => Some(Self::StoreThenUpdate),
            _ => None,
        }
    }
}

fn lazy_fields(class: &SyntaxNode) -> BTreeSet<String> {
    let mut names = BTreeSet::new();
    for member in members_of(class) {
        if member.node.kind != "fieldDeclaration" {
            continue;
        }
        let modifiers = holder_modifiers(member.holder);
        let has = |name: &str| modifiers.iter().any(|m| m == name);
        let declared = member
            .node
            .children
            .iter()
            .find(|c| c.kind == "typeType" || c.kind == "typeTypeOrVoid")
            .map(text);
        let object = declared.is_some_and(|ty| !PRIMITIVES.contains(&ty.as_str()));
        if has("static") && !has("volatile") && !has("final") && object {
            names.extend(field_names(member.node));
        }
    }
    names
}

fn locked(ancestors: &[&SyntaxNode]) -> bool {
    ancestors
        .iter()
        .any(|a| a.kind == STATEMENT && first_is(a, "'synchronized'"))
}

fn lazy_assignment(branch: &SyntaxNode, field: &str, mode: LazyMode, out: &mut Vec<Hit>) {
    let store = regex(&format!("^(?:[\\w.]+\\.)?{field}=new[\\w.<>]*\\(.*;$"));
    let used = regex(&format!("(?<![\\w]){field}\\."));
    let whole = text(branch);
    for inner in visits(branch, &|k| k == STATEMENT) {
        let stored = text(inner.node);
        if locked(&inner.ancestors) || !store.is_whole_match(&stored) {
            continue;
        }
        let after = whole
            .find(&stored)
            .map_or("", |at| &whole[at + stored.len()..]);
        if used.is_match(after) == (mode == LazyMode::StoreThenUpdate) {
            out.push(Hit::at(inner.node.span));
        }
    }
}

fn scan_method(method: &SyntaxNode, fields: &BTreeSet<String>, mode: LazyMode, out: &mut Vec<Hit>) {
    for visit in visits(method, &|k| k == STATEMENT) {
        if !first_is(visit.node, "'if'") || locked(&visit.ancestors) {
            continue;
        }
        let conditions = kids(visit.node, EXPRESSION);
        let branches = kids(visit.node, STATEMENT);
        let (Some(condition), Some(branch)) = (conditions.first(), branches.first()) else {
            continue;
        };
        let written = text(condition);
        for field in fields
            .iter()
            .filter(|f| written == format!("{f}==null") || written == format!("null=={f}"))
        {
            lazy_assignment(branch, field, mode, out);
        }
    }
}

/// `if (F == null) F = new T();` of a static field in a method that holds no lock.
pub fn lazy_static_init(mode: LazyMode) -> FindBoxed {
    Box::new(move |root, _| {
        let mut hits = Vec::new();
        for visit in visits(root, &|k| k == "classDeclaration") {
            let fields = lazy_fields(visit.node);
            if fields.is_empty() {
                continue;
            }
            for member in members_of(visit.node)
                .into_iter()
                .filter(|m| m.node.kind == "methodDeclaration")
            {
                if !holder_modifiers(member.holder)
                    .iter()
                    .any(|m| m == "synchronized")
                {
                    scan_method(member.node, &fields, mode, &mut hits);
                }
            }
        }
        hits
    })
}

// ---- wait-context ----

/// What the wait-context check reports.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WaitMode {
    /// A wait with two different locks held.
    TwoLocks,
    /// A wait that no condition guards.
    Unconditional,
}

impl WaitMode {
    /// The mode a rule names.
    pub fn named(name: &str) -> Option<Self> {
        match name {
            "two-locks" => Some(Self::TwoLocks),
            "unconditional" => Some(Self::Unconditional),
            _ => None,
        }
    }
}

fn is_wait(call: &SyntaxNode) -> bool {
    let arguments = kid(call, "arguments")
        .and_then(|list| kid(list, "expressionList"))
        .map_or(0, |list| kids(list, EXPRESSION).len());
    kid(call, "identifier").is_some_and(|name| text(name) == "wait") && arguments <= MAX_ARGUMENTS
}

/// The name of a class, qualified or not.
static CLASS_NAME: LazyLock<Builtin> =
    LazyLock::new(|| regex("(?:\\w+\\.)*[A-Z]\\w*[a-z]\\w*"));

/// A receiver named like a class, as in `ObjectUtils.wait(..)`, is a static helper.
fn static_receiver(call: &SyntaxNode, ancestors: &[&SyntaxNode]) -> bool {
    let Some(parent) = ancestors.last() else {
        return false;
    };
    let parts = &parent.children;
    parts.len() > 2
        && std::ptr::eq(&parts[2], call)
        && CLASS_NAME.is_whole_match(&text(&parts[0]))
}

fn block_lock<'a>(
    node: &'a SyntaxNode,
    locks: &mut BTreeSet<String>,
    region: Option<&'a SyntaxNode>,
) -> Option<&'a SyntaxNode> {
    let parts = &node.children;
    if node.kind == STATEMENT && parts.len() > 2 && parts[0].kind == "'synchronized'" {
        locks.insert(text(&parts[2]));
        return Some(node);
    }
    region
}

fn method_lock<'a>(
    ancestors: &[&'a SyntaxNode],
    index: usize,
    locks: &mut BTreeSet<String>,
    region: Option<&'a SyntaxNode>,
) -> Option<&'a SyntaxNode> {
    let stop = ancestors[index];
    if index < 2 || stop.kind != "methodDeclaration" {
        return region;
    }
    let modifiers = holder_modifiers(ancestors[index - 2]);
    if modifiers.iter().any(|m| m == "synchronized") {
        locks.insert(
            if modifiers.iter().any(|m| m == "static") {
                "<class>"
            } else {
                "this"
            }
            .to_owned(),
        );
        return region.or(Some(stop));
    }
    region
}

fn is_branch(node: &SyntaxNode) -> bool {
    if node.children.is_empty() {
        return false;
    }
    if node.kind == STATEMENT {
        return BRANCHES.contains(&node.children[0].kind.as_str());
    }
    node.kind == EXPRESSION && node.children.iter().any(|c| c.kind == "'?'")
}

fn branch_before(region: &SyntaxNode, call: &SyntaxNode) -> bool {
    all_descendants(region)
        .into_iter()
        .filter(|n| n.span.start_offset() < call.span.start_offset())
        .any(is_branch)
}

fn wait_reported(call: &SyntaxNode, ancestors: &[&SyntaxNode], mode: WaitMode) -> bool {
    let mut locks = BTreeSet::new();
    let mut region = None;
    for index in (0..ancestors.len()).rev() {
        let ancestor = ancestors[index];
        if STOPS.contains(&ancestor.kind.as_str()) {
            region = method_lock(ancestors, index, &mut locks, region);
            break;
        }
        region = block_lock(ancestor, &mut locks, region);
    }
    match mode {
        WaitMode::TwoLocks => locks.len() > 1,
        WaitMode::Unconditional => region.is_some_and(|r| !branch_before(r, call)),
    }
}

/// A call of `wait` by the locks held around it.
pub fn wait_context(mode: WaitMode) -> FindBoxed {
    Box::new(move |root, _| {
        visits(root, &|k| k == "methodCall")
            .into_iter()
            .filter(|v| {
                is_wait(v.node)
                    && !static_receiver(v.node, &v.ancestors)
                    && wait_reported(v.node, &v.ancestors, mode)
            })
            .map(|v| Hit::at(v.node.span))
            .collect()
    })
}
