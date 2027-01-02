//! Which fields each method reads and writes, under which lock, and which methods can run with none.
use ward_analysis_engine::domain::regex::Builtin;
use crate::domain::checks::jnodes::{Member, field_names, holder_modifiers, imported, kid, members_of, resolves};
use crate::domain::checks::members;
use crate::domain::checks::finder_checks::all_descendants;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::LazyLock;
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::text;

const STOPS: [&str; 2] = ["classBody", "lambdaExpression"];
const SKIPPED: [&str; 4] = ["readObject", "clone", "close", "finalize"];
const SYNCHRONIZED_LOCK: usize = 2;
const SYNCHRONIZED_BLOCK: usize = 4;
const BINARY_PARTS: usize = 3;
const UNARY_PARTS: usize = 2;
const SECOND_LAST: usize = 2;

pub(crate) fn regex(source: &str) -> Builtin {
    Builtin::new(source)
}

/// The lock held at a place.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Lock {
    /// No lock.
    None,
    /// The monitor of this object.
    This,
    /// Another lock.
    Other,
}

/// Whether an access reads or writes.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    /// A read.
    Read,
    /// A write.
    Write,
}

/// A field of the class.
pub struct Field {
    /// The name.
    pub name: String,
    /// The written type.
    pub ty: String,
    /// The modifier and annotation texts.
    pub modifiers: Vec<String>,
}

impl Field {
    /// Whether the field has the modifier.
    #[must_use]
    pub fn has(&self, modifier: &str) -> bool {
        self.modifiers.iter().any(|m| m == modifier)
    }
}

/// One access of a field.
pub struct Access<'a> {
    /// The name of the field.
    pub field: String,
    /// Where it is.
    pub node: &'a SyntaxNode,
    /// Read or write.
    pub kind: Kind,
    /// A read-modify-write.
    pub arithmetic: bool,
    /// The field is the receiver of a call.
    pub receiver: bool,
    /// The lock held there.
    pub lock: Lock,
    /// The method that holds the access.
    pub method: String,
}

#[derive(Clone, Copy)]
struct Site<'s> {
    lock: Lock,
    method: &'s str,
    shadow: &'s BTreeSet<String>,
}

impl<'s> Site<'s> {
    fn under(self, lock: Lock) -> Self {
        Self { lock, ..self }
    }
}

struct Call {
    callee: String,
    caller: String,
    lock: Lock,
}

#[derive(Default)]
struct CallGraph {
    calls: Vec<Call>,
    public: BTreeSet<String>,
    non_private: BTreeSet<String>,
    declared: BTreeSet<String>,
    locked: BTreeSet<String>,
}

impl CallGraph {
    fn declare(&mut self, name: &str, modifiers: &[String]) {
        self.declared.insert(name.to_owned());
        if modifiers.iter().any(|m| m == "public") {
            self.public.insert(name.to_owned());
        }
        if !modifiers.iter().any(|m| m == "private") {
            self.non_private.insert(name.to_owned());
        }
    }

    fn only_locked(&self, name: &str) -> bool {
        let mut sites = self
            .calls
            .iter()
            .filter(|c| c.callee == name && c.caller != name)
            .peekable();
        sites.peek().is_some()
            && sites.all(|c| c.lock == Lock::This || self.locked.contains(&c.caller))
    }

    fn resolve(&mut self) {
        let mut changed = true;
        while changed {
            changed = false;
            let found: Vec<String> = self
                .declared
                .iter()
                .filter(|n| {
                    !self.public.contains(*n) && !self.locked.contains(*n) && self.only_locked(n)
                })
                .cloned()
                .collect();
            for name in found {
                changed |= self.locked.insert(name);
            }
        }
    }

    fn reachable(&self, method: &str, visited: &mut BTreeSet<String>) -> bool {
        self.non_private.contains(method)
            || (visited.insert(method.to_owned())
                && self
                .calls
                .iter()
                .filter(|c| c.callee == method && c.caller != method && c.lock == Lock::None)
                .any(|c| self.reachable(&c.caller, visited)))
    }
}

/// The call that takes a lock, with the name of the lock.
static ACQUIRE: LazyLock<Builtin> = LazyLock::new(|| {
    regex("^(?:this\\.)?(\\w+)(\\.writeLock\\(\\))?\\.(?:lock|lockInterruptibly)\\(\\);$")
});
/// The call that tries to take a lock, with the name of the lock.
static TRY_LOCK: LazyLock<Builtin> = LazyLock::new(|| {
    regex("^(?:this\\.)?(\\w+)(\\.writeLock\\(\\))?\\.tryLock\\([^;]*\\)$")
});

struct LockRegions;

impl LockRegions {
    fn key(call: &Builtin, written: &str, fields: &BTreeMap<String, Field>) -> Option<String> {
        let found = call.captures(written)?;
        let name = found.text(1);
        let write = found.get(2).is_some();
        let field = fields.get(name)?;
        let known = if write {
            field.ty.ends_with("ReadWriteLock")
        } else {
            field.ty.ends_with("Lock")
        };
        known.then(|| format!("{name}{}", if write { ".writeLock()" } else { "" }))
    }

    fn held(node: &SyntaxNode, fields: &BTreeMap<String, Field>) -> Vec<bool> {
        let mut held = vec![false; node.children.len()];
        if node.kind != "block" {
            return held;
        }
        let mut open = String::new();
        for (index, child) in node.children.iter().enumerate() {
            if open.is_empty() {
                open = Self::key(&ACQUIRE, &text(child), fields).unwrap_or_default();
            } else {
                held[index] = true;
                if releases(child, &open) {
                    open.clear();
                }
            }
        }
        held
    }

    fn try_locks(
        statement: &SyntaxNode,
        index: usize,
        fields: &BTreeMap<String, Field>,
    ) -> bool {
        let parts = &statement.children;
        statement.kind == "statement"
            && parts.first().is_some_and(|p| p.kind == "'if'")
            && index > 0
            && parts[index - 1].kind == "parExpression"
            && Self::key(&TRY_LOCK, &inner(&parts[index - 1]), fields).is_some()
    }
}

fn inner(condition: &SyntaxNode) -> String {
    let written = text(condition);
    if written.starts_with('(') && written.ends_with(')') {
        written[1..written.len() - 1].to_owned()
    } else {
        written
    }
}

fn releases(child: &SyntaxNode, key: &str) -> bool {
    let written = text(child);
    let unlock = format!("{key}.unlock();");
    let plain = written.strip_prefix("this.").unwrap_or(&written);
    plain == unlock
        || (written.starts_with("try")
            && written
            .find("finally")
            .is_some_and(|at| written[at..].contains(&unlock)))
}

fn unary(parts: &[SyntaxNode], index: usize) -> bool {
    matches!(parts[index].kind.as_str(), "'++'" | "'--'")
}

fn same(a: &SyntaxNode, b: &SyntaxNode) -> bool {
    std::ptr::eq(a, b)
}

fn writes(outer: Option<&SyntaxNode>, parts: &[SyntaxNode], wrapper: &SyntaxNode) -> bool {
    if parts.is_empty() {
        return false;
    }
    if outer.is_some_and(crate::domain::checks::jsyntax::is_assignment) {
        return same(&parts[0], wrapper);
    }
    parts.len() == UNARY_PARTS
        && ((unary(parts, 1) && same(&parts[0], wrapper))
            || (unary(parts, 0) && same(&parts[1], wrapper)))
}

fn reads_arithmetically(value: &SyntaxNode, name: &str) -> bool {
    const OPERATORS: [&str; 11] = [
        "'+'", "'-'", "'*'", "'/'", "'%'", "'&'", "'|'", "'^'", "'<<'", "'>>'", "'>>>'",
    ];
    all_descendants(value)
        .into_iter()
        .filter(|n| n.kind == "expression" && n.children.len() == BINARY_PARTS)
        .filter(|n| OPERATORS.contains(&n.children[1].kind.as_str()))
        .any(|n| {
            all_descendants(n)
                .into_iter()
                .any(|id| id.kind == "identifier" && text(id) == name)
        })
}

fn arithmetic(parts: &[SyntaxNode], name: &str) -> bool {
    parts.len() == UNARY_PARTS || parts[1].kind != "'='" || reads_arithmetically(&parts[2], name)
}

fn shape(wrapper: &SyntaxNode, outer: Option<&SyntaxNode>, name: &str) -> (Kind, bool, bool) {
    let parts: &[SyntaxNode] = match outer {
        Some(o) if o.kind == "expression" => &o.children,
        _ => &[],
    };
    let write = writes(outer, parts, wrapper);
    let receiver =
        parts.len() == BINARY_PARTS && same(&parts[0], wrapper) && parts[2].kind == "methodCall";
    (
        if write { Kind::Write } else { Kind::Read },
        write && arithmetic(parts, name),
        receiver,
    )
}

fn is_name(primary: &SyntaxNode) -> bool {
    primary.kind == "primary"
        && primary.children.len() == 1
        && primary.children[0].kind == "identifier"
}

fn is_this_field(node: &SyntaxNode) -> bool {
    let parts = &node.children;
    node.kind == "expression"
        && parts.len() == BINARY_PARTS
        && parts[1].kind == "'.'"
        && parts[2].kind == "identifier"
        && text(&parts[0]) == "this"
}

/// The names a method or constructor declares as parameters or locals.
#[must_use]
pub fn declared_names(declaration: &SyntaxNode) -> BTreeSet<String> {
    all_descendants(declaration)
        .into_iter()
        .filter(|n| n.kind == "variableDeclaratorId")
        .map(text)
        .collect()
}

/// The reads and writes of the fields of one class.
pub struct FieldAccessScan<'a> {
    /// The fields by name.
    pub fields: BTreeMap<String, Field>,
    /// The accesses found.
    pub accesses: Vec<Access<'a>>,
    graph: CallGraph,
}

// Building the scan and answering about it.
impl<'a> FieldAccessScan<'a> {
    /// Reads the fields of `class` and scans every method of it.
    #[must_use]
    pub fn new(class: &'a SyntaxNode) -> Self {
        let (mut scan, all) = Self::read_fields(class);
        for member in all.iter().filter(|m| m.node.kind == members::METHOD) {
            scan.method(member.holder, member.node);
        }
        scan.graph.resolve();
        scan
    }

    /// Reads only the fields of `class`; the caller scans its regions.
    #[must_use]
    pub fn fields_only(class: &'a SyntaxNode) -> Self {
        Self::read_fields(class).0
    }

    fn read_fields(class: &'a SyntaxNode) -> (Self, Vec<Member<'a>>) {
        let mut scan = Self {
            fields: BTreeMap::new(),
            accesses: Vec::new(),
            graph: CallGraph::default(),
        };
        let all = members_of(class);
        for member in all.iter().filter(|m| m.node.kind == members::FIELD) {
            let ty = member
                .node
                .children
                .iter()
                .find(|c| c.kind == "typeType" || c.kind == "typeTypeOrVoid")
                .map(text)
                .unwrap_or_default();
            for name in field_names(member.node) {
                let field = Field {
                    name: name.clone(),
                    ty: ty.clone(),
                    modifiers: holder_modifiers(member.holder),
                };
                scan.fields.insert(name, field);
            }
        }
        (scan, all)
    }

    fn method(&mut self, holder: &'a SyntaxNode, declaration: &'a SyntaxNode) {
        let name = crate::domain::checks::jnodes::name(declaration);
        let modifiers = holder_modifiers(holder);
        self.graph.declare(&name, &modifiers);
        if !SKIPPED.contains(&name.as_str()) {
            let base = if !modifiers.iter().any(|m| m == "synchronized") {
                Lock::None
            } else if modifiers.iter().any(|m| m == "static") {
                Lock::Other
            } else {
                Lock::This
            };
            self.scan_region(declaration, base, &name, &declared_names(declaration));
        }
    }

    /// Walks a region as part of method `key`, with `base` held.
    pub fn scan_region(
        &mut self,
        region: &'a SyntaxNode,
        base: Lock,
        key: &str,
        shadow: &BTreeSet<String>,
    ) {
        let site = Site {
            lock: base,
            method: key,
            shadow,
        };
        self.walk(region, site, &mut Vec::new());
    }

    /// The methods that `caller` calls on its own object.
    #[must_use]
    pub fn callees(&self, caller: &str) -> BTreeSet<String> {
        self.graph
            .calls
            .iter()
            .filter(|c| c.caller == caller)
            .map(|c| c.callee.clone())
            .collect()
    }

    /// Whether `method` can run with no lock held.
    #[must_use]
    pub fn reachable(&self, method: &str) -> bool {
        self.graph.reachable(method, &mut BTreeSet::new())
    }
}

// Walking the bodies of the methods and recording each access.
impl<'a> FieldAccessScan<'a> {
    fn walk(&mut self, node: &'a SyntaxNode, site: Site<'_>, path: &mut Vec<&'a SyntaxNode>) {
        if STOPS.contains(&node.kind.as_str()) {
            return;
        }
        self.record(node, site, path);
        path.push(node);
        let locked = LockRegions::held(node, &self.fields);
        for (index, child) in node.children.iter().enumerate() {
            let inner = self.inner(node, index, site, &locked);
            self.walk(child, inner, path);
        }
        path.pop();
    }

    fn inner<'s>(
        &self,
        node: &SyntaxNode,
        index: usize,
        site: Site<'s>,
        locked: &[bool],
    ) -> Site<'s> {
        if is_synchronized(node) && index == SYNCHRONIZED_BLOCK {
            let own = text(&node.children[SYNCHRONIZED_LOCK]) == "this";
            return site.under(if own || site.lock == Lock::This {
                Lock::This
            } else {
                Lock::Other
            });
        }
        if locked[index] || LockRegions::try_locks(node, index, &self.fields) {
            return site.under(if site.lock == Lock::This {
                Lock::This
            } else {
                Lock::Other
            });
        }
        site
    }

    fn record(&mut self, node: &'a SyntaxNode, site: Site<'_>, path: &[&'a SyntaxNode]) {
        let parent = path.last().copied();
        if node.kind == "methodCall" {
            self.call(node, site, parent);
        } else if let Some(up) = parent.filter(|_| is_this_field(node)) {
            self.add(&text(&node.children[2]), node, node, Some(up), site);
        } else if let Some(up) = parent.filter(|_| is_name(node)) {
            let outer = path.len().checked_sub(SECOND_LAST).map(|at| path[at]);
            self.add(&text(node), node, up, outer, site);
        }
    }

    fn add(
        &mut self,
        name: &str,
        node: &'a SyntaxNode,
        wrapper: &SyntaxNode,
        outer: Option<&SyntaxNode>,
        site: Site<'_>,
    ) {
        if !self.fields.contains_key(name) || site.shadow.contains(name) {
            return;
        }
        let (kind, arithmetic, receiver) = shape(wrapper, outer, name);
        self.accesses.push(Access {
            field: name.to_owned(),
            node,
            kind,
            arithmetic,
            receiver,
            lock: site.lock,
            method: site.method.to_owned(),
        });
    }

    fn call(&mut self, node: &SyntaxNode, site: Site<'_>, parent: Option<&SyntaxNode>) {
        let own = parent.is_some_and(|p| {
            p.kind == "expression"
                && (p.children.len() == 1
                    || (p.children.len() == BINARY_PARTS && text(&p.children[0]) == "this"))
        });
        let name = kid(node, "identifier").map(text).unwrap_or_default();
        if own && !name.is_empty() {
            self.graph.calls.push(Call {
                callee: name,
                caller: site.method.to_owned(),
                lock: site.lock,
            });
        }
    }
}

fn is_synchronized(node: &SyntaxNode) -> bool {
    node.kind == "statement"
        && node.children.len() > SYNCHRONIZED_BLOCK
        && node.children[0].kind == "'synchronized'"
}

// ---- multi-threaded classes ----

const ATOMIC_EXTRA: [&str; 4] = [
    "LongAdder",
    "DoubleAdder",
    "LongAccumulator",
    "DoubleAccumulator",
];

fn in_package(ty: &str, simple: &str, package: &str, imports: &BTreeSet<String>) -> bool {
    ty.starts_with(&format!("{package}."))
        || resolves(imports, simple, &format!("{package}.{simple}"))
}

fn concurrent(ty: &str, imports: &BTreeSet<String>) -> bool {
    let bare = ty.split('<').next().unwrap_or_default();
    let simple = bare.rsplit('.').next().unwrap_or_default();
    let atomic = simple.starts_with("Atomic") || ATOMIC_EXTRA.contains(&simple);
    (atomic && in_package(ty, simple, "java.util.concurrent.atomic", imports))
        || (["Lock", "ReentrantLock"].contains(&simple)
            && in_package(ty, simple, "java.util.concurrent.locks", imports))
}

fn locks(holder: &SyntaxNode) -> bool {
    holder_modifiers(holder).iter().any(|m| m == "synchronized")
        || all_descendants(holder).into_iter().any(|n| {
            n.kind == "statement"
                && n.children
                    .first()
                    .is_some_and(|c| c.kind == "'synchronized'")
        })
}

/// The `@NotThreadSafe` annotation.
static NOT_THREAD_SAFE: LazyLock<Builtin> =
    LazyLock::new(|| regex("^@(?:[\\w.]*\\.)?NotThreadSafe(?:\\(.*)?$"));

/// Whether the modifiers carry `@NotThreadSafe`.
#[must_use]
pub fn not_thread_safe(modifiers: &[String]) -> bool {
    modifiers.iter().any(|m| NOT_THREAD_SAFE.is_match(m))
}

/// Whether other code runs the class in several threads.
#[must_use]
pub fn multi_threaded(class: &SyntaxNode, root_imports: &BTreeSet<String>) -> bool {
    let all = members_of(class);
    crate::domain::checks::tests::junit_serial::implemented(class)
        .iter()
        .any(|n| n == "Runnable")
        || crate::domain::checks::tests::junit_serial::superclass(class).is_some_and(|n| n == "Thread")
        || all
        .iter()
        .filter(|m| m.node.kind == members::FIELD)
        .any(|m| {
            holder_modifiers(m.holder).iter().any(|x| x == "volatile")
                || concurrent(
                    &m.node
                        .children
                        .iter()
                        .find(|c| c.kind == "typeType" || c.kind == "typeTypeOrVoid")
                        .map(text)
                        .unwrap_or_default(),
                    root_imports,
                )
        })
        || all
        .iter()
        .filter(|m| m.node.kind == members::METHOD || m.node.kind == members::CONSTRUCTOR)
        .any(|m| locks(m.holder))
}

/// The imports of a file.
#[must_use]
pub fn imports_of(root: &SyntaxNode) -> BTreeSet<String> {
    imported(root)
}
