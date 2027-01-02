//! What the inconsistent-synchronization check reads from one class: its methods, the instance
//! fields it may report, and the private or protected methods that are only ever called with the
//! lock on `this` held. It is empty when the class has something the check cannot read, such as
//! two methods with the same name and parameter count, or a lock taken on a call result.
use crate::domain::checks::jnodes::{Member, kid, kids, members_of, name};
use crate::domain::checks::finder_checks::{all_descendants, descendants};
use std::collections::BTreeSet;
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::{Visit, leaves, text, visits};

const METHOD: &str = "methodDeclaration";
const FIELD: &str = "fieldDeclaration";
const EXPRESSION: &str = "expression";
const STATEMENT: &str = "statement";
const METHOD_CALL: &str = "methodCall";
const DECLARATOR_ID: &str = "variableDeclaratorId";
const MODIFIER_KINDS: [&str; 3] = ["modifier", "classOrInterfaceModifier", "annotation"];
const NESTED: [&str; 6] = [
    "lambdaExpression",
    "classBody",
    "classDeclaration",
    "interfaceDeclaration",
    "enumDeclaration",
    "recordDeclaration",
];
const SPECIAL: [&str; 8] = [
    "toString",
    "init",
    "initialize",
    "dispose",
    "writeObject",
    "_jspInit",
    "_jspDestroy",
    "this",
];
const CALL_ON_THIS_PARTS: usize = 3;

/// A method with a body.
pub struct SyncMethod<'a> {
    /// The declaration.
    pub node: &'a SyntaxNode,
    /// The name.
    pub name: String,
    /// The number of parameters.
    pub arity: usize,
    /// Whether it is public.
    pub is_public: bool,
    /// Whether it is static.
    pub is_static: bool,
    sync: bool,
}

impl SyncMethod<'_> {
    /// Whether calling the method takes the lock on `this`.
    #[must_use]
    pub const fn locks_this(&self) -> bool {
        self.sync && !self.is_static
    }

    /// Whether the method has a name that the detector treats as a constructor.
    #[must_use]
    pub fn is_special(&self) -> bool {
        special(&self.name)
    }
}

/// Whether `name` is one that the detector treats as a constructor.
#[must_use]
pub fn special(name: &str) -> bool {
    SPECIAL.contains(&name)
}

/// What the check reads from a class.
pub struct SyncModel<'a> {
    /// The methods with a body.
    pub methods: Vec<SyncMethod<'a>>,
    /// The fields the check may report, in order, each with the node of its name.
    pub fields: Vec<(String, &'a SyntaxNode)>,
    /// Every non-static field of the class, of any visibility.
    pub instance_fields: BTreeSet<String>,
    locked: BTreeSet<usize>,
}

impl SyncModel<'_> {
    /// Whether the method at `index` is only called with the lock on `this` held.
    #[must_use]
    pub fn locked_method(&self, index: usize) -> bool {
        self.locked.contains(&index)
    }
}

fn has(member: &Member<'_>, modifier: &str) -> bool {
    member
        .holder
        .children
        .iter()
        .filter(|child| MODIFIER_KINDS.contains(&child.kind.as_str()))
        .any(|child| text(child) == modifier)
}

fn arity(method: &SyntaxNode) -> usize {
    let list = kid(method, "formalParameters").unwrap_or(method);
    all_descendants(list)
        .iter()
        .filter(|node| node.kind == "formalParameter" || node.kind == "lastFormalParameter")
        .count()
}

fn methods_in<'a>(members: &[Member<'a>]) -> Vec<SyncMethod<'a>> {
    members
        .iter()
        .filter(|member| member.node.kind == METHOD && kid(member.node, "methodBody").is_some())
        .map(|member| SyncMethod {
            node: member.node,
            name: name(member.node),
            arity: arity(member.node),
            is_public: has(member, "public"),
            is_static: has(member, "static"),
            sync: has(member, "synchronized"),
        })
        .collect()
}

fn distinct(methods: &[SyncMethod<'_>]) -> bool {
    let keys: BTreeSet<(&str, usize)> = methods.iter().map(|m| (m.name.as_str(), m.arity)).collect();
    keys.len() == methods.len()
}

impl<'a> SyncModel<'a> {
    /// Reads the class, or nothing when it holds something the check cannot read.
    #[must_use]
    pub fn of(class: &'a SyntaxNode) -> Option<Self> {
        let members = members_of(class);
        let methods = methods_in(&members);
        let nested = nested_names(class);
        let readable = distinct(&methods)
            && methods.iter().all(|m| !nested.contains(&m.name))
            && !locks_on_call(class);
        if !readable {
            return None;
        }
        let (mut fields, instance_fields) = fields_of(&members);
        fields.retain(|(field, _)| !nested.contains(field) && !in_finally(class, field));
        let locked = locked_methods(&members, &methods);
        Some(Self {
            methods,
            fields,
            instance_fields,
            locked,
        })
    }
}

type Fields<'a> = (Vec<(String, &'a SyntaxNode)>, BTreeSet<String>);

fn fields_of<'a>(members: &[Member<'a>]) -> Fields<'a> {
    let mut candidates: Vec<(String, &SyntaxNode)> = Vec::new();
    let mut instance = BTreeSet::new();
    for member in members {
        if member.node.kind != FIELD || has(member, "static") {
            continue;
        }
        let candidate = !["public", "volatile", "final"]
            .iter()
            .any(|modifier| has(member, modifier))
            && !guarded_by_this(member);
        for id in descendants(member.node, DECLARATOR_ID) {
            let field = text(id);
            instance.insert(field.clone());
            if candidate {
                add_candidate(&mut candidates, field, id);
            }
        }
    }
    (candidates, instance)
}

fn add_candidate<'a>(
    candidates: &mut Vec<(String, &'a SyntaxNode)>,
    field: String,
    id: &'a SyntaxNode,
) {
    match candidates.iter_mut().find(|(known, _)| *known == field) {
        Some(slot) => slot.1 = id,
        None => candidates.push((field, id)),
    }
}

fn guarded_by_this(member: &Member<'_>) -> bool {
    member.holder.children.iter().map(text).any(|written| {
        written.starts_with("@GuardedBy") && written.contains("\"this\"")
    })
}

fn nested_names(class: &SyntaxNode) -> BTreeSet<String> {
    let own_body = kid(class, "classBody");
    all_descendants(class)
        .into_iter()
        .filter(|node| NESTED.contains(&node.kind.as_str()))
        .filter(|node| !own_body.is_some_and(|body| std::ptr::eq(*node, body)))
        .flat_map(leaves)
        .filter(|leaf| leaf.kind == "IDENTIFIER")
        .map(text)
        .collect()
}

fn locks_on_call(class: &SyntaxNode) -> bool {
    visits(class, &|kind| kind == STATEMENT)
        .iter()
        .filter_map(|visit| lock_of(visit.node))
        .any(|lock| lock.contains('('))
}

fn in_finally(class: &SyntaxNode, field: &str) -> bool {
    visits(class, &|kind| kind == "finallyBlock")
        .iter()
        .any(|visit| leaves(visit.node).iter().any(|leaf| text(leaf) == field))
}

/// The text of the lock of a `synchronized` statement, if it is one.
#[must_use]
pub fn lock_of(statement: &SyntaxNode) -> Option<String> {
    let first = statement.children.first()?;
    if first.kind != "'synchronized'" {
        return None;
    }
    kids(statement, EXPRESSION).first().map(|lock| text(lock))
}

/// Whether `ancestors` hold a `synchronized (this)` statement.
#[must_use]
pub fn inside_lock_on_this(ancestors: &[&SyntaxNode]) -> bool {
    ancestors
        .iter()
        .filter(|ancestor| ancestor.kind == STATEMENT)
        .any(|ancestor| lock_of(ancestor).is_some_and(|lock| lock == "this"))
}

/// A call of a method of the class on `this`, with where it sits.
struct Site {
    caller: Option<usize>,
    target: usize,
    lock_held: bool,
}

fn locked_methods(members: &[Member<'_>], methods: &[SyncMethod<'_>]) -> BTreeSet<usize> {
    let mut sites = Vec::new();
    for (index, method) in methods.iter().enumerate() {
        sites.extend(sites_in(method.node, Some(index), method.locks_this(), methods));
    }
    for member in members {
        if member.node.kind == "constructorDeclaration" {
            sites.extend(sites_in(member.node, None, false, methods));
        }
    }
    let held = held_methods(&sites, methods);
    let free = not_unlocked(&sites, methods);
    held.intersection(&free).copied().collect()
}

/// The methods that no call site outside a held lock or a constructor-like method reaches.
fn not_unlocked(sites: &[Site], methods: &[SyncMethod<'_>]) -> BTreeSet<usize> {
    let mut free: BTreeSet<usize> = (0..methods.len())
        .filter(|index| !methods[*index].is_public || methods[*index].is_special())
        .collect();
    let mut changed = true;
    while changed {
        changed = false;
        for site in sites {
            let caller_free = site.caller.is_none_or(|caller| free.contains(&caller));
            if !site.lock_held && !caller_free && free.remove(&site.target) {
                changed = true;
            }
        }
    }
    free
}

/// The synchronized methods and every method that a held lock reaches.
fn held_methods(sites: &[Site], methods: &[SyncMethod<'_>]) -> BTreeSet<usize> {
    let mut held: BTreeSet<usize> = (0..methods.len())
        .filter(|index| methods[*index].locks_this())
        .collect();
    let mut changed = true;
    while changed {
        changed = false;
        for site in sites {
            let caller_held = site.caller.is_some_and(|caller| held.contains(&caller));
            if (site.lock_held || caller_held) && held.insert(site.target) {
                changed = true;
            }
        }
    }
    held
}

fn sites_in(
    body: &SyntaxNode,
    caller: Option<usize>,
    whole_body_locked: bool,
    methods: &[SyncMethod<'_>],
) -> Vec<Site> {
    visits(body, &|kind| kind == EXPRESSION)
        .iter()
        .filter_map(|visit| site_of(visit, caller, whole_body_locked, methods))
        .collect()
}

fn site_of(
    visit: &Visit<'_>,
    caller: Option<usize>,
    whole_body_locked: bool,
    methods: &[SyncMethod<'_>],
) -> Option<Site> {
    let call = call_on(visit.node)?;
    let called = name(call);
    let count = argument_count(call);
    let target = methods
        .iter()
        .position(|method| method.name == called && method.arity == count)?;
    Some(Site {
        caller,
        target,
        lock_held: whole_body_locked || inside_lock_on_this(&visit.ancestors),
    })
}

/// The method call of `m(...)` or `this.m(...)`.
fn call_on(expression: &SyntaxNode) -> Option<&SyntaxNode> {
    let parts = &expression.children;
    if parts.len() == 1 && parts[0].kind == METHOD_CALL {
        return Some(&parts[0]);
    }
    let on_this = parts.len() == CALL_ON_THIS_PARTS
        && parts[0].kind == EXPRESSION
        && text(&parts[0]) == "this"
        && parts[2].kind == METHOD_CALL;
    on_this.then(|| &parts[2])
}

fn argument_count(call: &SyntaxNode) -> usize {
    descendants(call, "expressionList")
        .first()
        .map_or(0, |list| kids(list, EXPRESSION).len())
}
