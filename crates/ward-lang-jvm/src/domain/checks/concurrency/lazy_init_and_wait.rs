//! Checks on locks: lazy static initialization and `wait` calls.
use ward_analysis_engine::domain::regex::Builtin;
use crate::domain::checks::jnodes::{field_names, holder_modifiers, kids, members_of};
use crate::domain::checks::finder_checks::{FindBoxed, Hit, all_descendants};
use std::cell::OnceCell;
use std::collections::BTreeSet;
use std::sync::LazyLock;
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::{Visit, text, visits};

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
    let arguments = call.child("arguments")
        .and_then(|list| list.child("expressionList"))
        .map_or(0, |list| kids(list, EXPRESSION).len());
    call.child("identifier").is_some_and(|name| text(name) == "wait") && arguments <= MAX_ARGUMENTS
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

// ---- unsynchronized-static-formatter ----

/// The formatters of `java.text`, which are not thread-safe.
const FORMATTERS: [&str; 6] = [
    "SimpleDateFormat",
    "DateFormat",
    "DecimalFormat",
    "NumberFormat",
    "MessageFormat",
    "ChoiceFormat",
];

/// A static formatter field, unless it is private and every use of it holds one same lock.
pub fn unsynchronized_static_formatter() -> FindBoxed {
    Box::new(|root, _| {
        // The expressions of the file as written, gathered once when a private field first asks.
        let expressions = OnceCell::<Vec<(String, Visit<'_>)>>::new();
        let written = || {
            let read = || visits(root, &|k| k == EXPRESSION).into_iter().map(|v| (text(v.node), v)).collect();
            expressions.get_or_init(read).as_slice()
        };
        visits(root, &|k| k == "fieldDeclaration")
            .into_iter()
            .filter(|visit| is_static_formatter(visit.node, &visit.ancestors))
            .filter(|visit| !guarded(&written, visit.node, &visit.ancestors))
            .map(|visit| Hit::at(visit.node.span))
            .collect()
    })
}

fn is_static_formatter(field: &SyntaxNode, ancestors: &[&SyntaxNode]) -> bool {
    let Some(written) = field.child("typeType").map(text) else {
        return false;
    };
    let simple = written.strip_prefix("java.text.").unwrap_or(&written);
    FORMATTERS.contains(&simple) && holds_word(ancestors, "static")
}

fn holds_word(ancestors: &[&SyntaxNode], word: &str) -> bool {
    ancestors
        .iter()
        .rfind(|a| a.kind == "classBodyDeclaration")
        .is_some_and(|holder| holder_modifiers(holder).iter().any(|m| m == word))
}

/// Whether each use of each declared name calls a method on the field while it holds the lock of
/// the field, or each does so in a static synchronized method of the class. A field that nothing
/// uses is not guarded.
fn guarded<'e, 'a: 'e>(
    written: &dyn Fn() -> &'e [(String, Visit<'a>)],
    field: &SyntaxNode,
    ancestors: &[&SyntaxNode],
) -> bool {
    let Some(class) = ancestors.iter().rfind(|a| a.kind == "classBody") else {
        return false;
    };
    if !holds_word(ancestors, "private") || referred_by_method(written(), field) {
        return false;
    }
    field_names(field).iter().all(|name| {
        let uses: Vec<Vec<&SyntaxNode>> = written()
            .iter()
            .filter(|(written, v)| names_field(written, name) && !is_lock(&v.ancestors))
            .map(|(_, v)| {
                let mut chain = v.ancestors.clone();
                chain.push(v.node);
                chain
            })
            .collect();
        !uses.is_empty()
            && uses.iter().all(|chain| is_receiver(chain))
            && (uses.iter().all(|chain| in_block_on(chain, name, class))
                || uses.iter().all(|chain| in_static_synchronized(chain, class)))
    })
}

fn names_field(written: &str, name: &str) -> bool {
    written == name || written.split_once('.').is_some_and(|(_, member)| member == name)
}

/// Whether the expression is the object that a `synchronized` statement locks.
fn is_lock(ancestors: &[&SyntaxNode]) -> bool {
    ancestors
        .last()
        .is_some_and(|parent| parent.kind == STATEMENT && first_is(parent, "'synchronized'"))
}

/// Whether a method reference takes one of the fields as its receiver and so hands it on.
fn referred_by_method(expressions: &[(String, Visit<'_>)], field: &SyntaxNode) -> bool {
    field_names(field).iter().any(|name| {
        expressions.iter().any(|(written, _)| {
            written
                .split_once("::")
                .is_some_and(|(owner, _)| owner.rsplit('.').next() == Some(name.as_str()))
        })
    })
}

/// Whether the field is only the receiver of a call, so that it does not leave the lock.
fn is_receiver(chain: &[&SyntaxNode]) -> bool {
    let [.., parent, named] = chain else {
        return false;
    };
    parent.kind == EXPRESSION
        && parent.children.first().is_some_and(|first| first.span == named.span)
        && parent.children.last().is_some_and(|last| last.kind == "methodCall")
}

/// The ancestors from the nearest, up to a body that runs later than the code around it.
fn running<'a, 'b>(chain: &'b [&'a SyntaxNode]) -> impl Iterator<Item = &'b &'a SyntaxNode> {
    chain.iter().rev().take_while(|a| !matches!(a.kind.as_str(), "lambdaExpression" | "classBody"))
}

fn in_block_on(chain: &[&SyntaxNode], name: &str, class: &SyntaxNode) -> bool {
    let own = chain
        .iter()
        .rposition(|a| std::ptr::eq(*a, class))
        .and_then(|at| at.checked_sub(1))
        .and_then(|at| chain[at].child("identifier"))
        .map(text);
    running(chain).any(|a| {
        a.kind == STATEMENT
            && first_is(a, "'synchronized'")
            && a.child(EXPRESSION).is_some_and(|lock| {
                let locked = text(lock);
                locked == name
                    || locked == format!("this.{name}")
                    || own.as_ref().is_some_and(|class| locked == format!("{class}.{name}"))
            })
    })
}

fn in_static_synchronized(chain: &[&SyntaxNode], class: &SyntaxNode) -> bool {
    let Some(at) = chain.iter().rposition(|a| a.kind == "classBodyDeclaration") else {
        return false;
    };
    let words = holder_modifiers(chain[at]);
    let own = at.checked_sub(1).is_some_and(|above| chain[above].span == class.span);
    let later = chain[at..].iter().any(|a| matches!(a.kind.as_str(), "lambdaExpression" | "classBody"));
    own && !later && ["static", "synchronized"].iter().all(|word| words.iter().any(|m| m == word))
}
