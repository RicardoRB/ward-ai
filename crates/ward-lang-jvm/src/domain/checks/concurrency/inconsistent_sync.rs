//! A field that a class accesses with the lock on `this` held most of the time but not always,
//! with the counts and thresholds of SpotBugs' FindInconsistentSync2: at least half of the
//! accesses are locked, the unlocked ones are not mostly reads, the field is written and read
//! outside constructors, and the unlocked accesses are not only in getters. The classes and fields
//! it cannot read are left out.
use crate::domain::checks::jnodes::modifiers;
use crate::domain::checks::finder_checks::{FindBoxed, Hit, all_descendants};
use crate::domain::checks::concurrency::sync_model::{SyncMethod, SyncModel, inside_lock_on_this};
use std::collections::BTreeSet;
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::{Visit, text, visits};

/// The ratio, 8 to 5, by which the biased unlocked reads are scaled before they are compared.
const BIAS_NUMERATOR: usize = 8;
const BIAS_DENOMINATOR: usize = 5;

const CLASS: &str = "classDeclaration";
const EXPRESSION: &str = "expression";
const MIN_SYNC_PERCENT: usize = 50;
const PERCENT: usize = 100;
const WRITE_BIAS: usize = 2;
const SKIPPED: [&str; 4] = ["readObject", "clone", "close", "finalize"];
const BINARY: usize = 3;
const UNARY: usize = 2;
const INDEX_PARTS: usize = 4;
const NOT_ASSIGNMENTS: [&str; 4] = ["'=='", "'!='", "'<='", "'>='"];

const READ: usize = 0;
const WRITE: usize = 1;
const NULL: usize = 2;

/// How the methods of a class read, write and null-check one field.
#[derive(Default, Clone, Copy)]
struct Counts {
    locked: [usize; 3],
    unlocked: [usize; 3],
    local_locks: usize,
    getter: usize,
}

impl Counts {
    /// The percentage of locked accesses when the field is reported.
    fn percent(&self) -> Option<usize> {
        let [read_locked, write_locked, null_locked] = self.locked;
        let [read_unlocked, write_unlocked, null_unlocked] = self.unlocked;
        let extra = if write_unlocked > 0 { null_locked } else { 0 };
        let locked = read_locked + write_locked + null_locked;
        let unlocked = read_unlocked + write_unlocked + null_unlocked;
        let biased_locked = read_locked + WRITE_BIAS * (write_locked + null_locked + extra);
        let biased_unlocked = read_unlocked + WRITE_BIAS * write_unlocked;
        let reported = unlocked > 0
            && locked > 0
            && self.local_locks > 0
            && write_locked + write_unlocked > 0
            && read_locked + read_unlocked > 0
            && !many_unlocked_reads(read_unlocked, biased_unlocked, biased_locked)
            && PERCENT * locked / (locked + unlocked) >= MIN_SYNC_PERCENT
            && self.getter < unlocked;
        reported.then(|| PERCENT * locked / (locked + unlocked + null_unlocked))
    }
}

/// SpotBugs weighs the unlocked accesses by 1.6, written here as 8 over 5 with the same
/// truncation.
fn many_unlocked_reads(read_unlocked: usize, biased_unlocked: usize, biased_locked: usize) -> bool {
    let scaled = (biased_unlocked.saturating_sub(1)) * BIAS_NUMERATOR / BIAS_DENOMINATOR;
    read_unlocked > 0 && scaled > biased_locked
}

/// The finder of an inconsistent-sync check.
pub fn inconsistent_sync() -> FindBoxed {
    Box::new(|root, _unit| {
        visits(root, &|kind| kind == CLASS)
            .iter()
            .filter(|visit| readable(visit))
            .filter_map(|visit| SyncModel::of(visit.node))
            .flat_map(|model| report(&model))
            .collect()
    })
}

fn readable(visit: &Visit<'_>) -> bool {
    let header = text(visit.node);
    let head = header.split('{').next().unwrap_or("");
    !modifiers(visit)
        .iter()
        .any(|modifier| modifier.starts_with("@NotThreadSafe"))
        && !head.contains("Servlet")
}

fn report(model: &SyncModel<'_>) -> Vec<Hit> {
    let counts = scan(model);
    model
        .fields
        .iter()
        .zip(counts)
        .filter_map(|((name, id), counted)| {
            let percent = counted.percent()?;
            Some(Hit::with_limit(id.span, name.clone(), percent.to_string()))
        })
        .collect()
}

/// The counts of each field the model may report, in the order of the fields.
fn scan(model: &SyncModel<'_>) -> Vec<Counts> {
    let mut counts = vec![Counts::default(); model.fields.len()];
    for (index, method) in model.methods.iter().enumerate() {
        if !method.is_static && !SKIPPED.contains(&method.name.as_str()) {
            scan_method(model, (index, method), &mut counts);
        }
    }
    counts
}

fn scan_method(model: &SyncModel<'_>, method: (usize, &SyncMethod<'_>), counts: &mut [Counts]) {
    let (index, method) = method;
    let locals: BTreeSet<String> = all_descendants(method.node)
        .iter()
        .filter(|node| node.kind == "variableDeclaratorId")
        .map(|node| text(node))
        .collect();
    let all = visits(method.node, &|kind| kind == EXPRESSION);
    let getter = possible_getter(model, &all, &locals);
    let field_names: BTreeSet<String> = model.fields.iter().map(|(name, _)| name.clone()).collect();
    for visit in &all {
        let Some(name) = reference(visit.node, &field_names, &locals) else {
            continue;
        };
        let Some(at) = model.fields.iter().position(|(known, _)| *known == name) else {
            continue;
        };
        let explicit = method.locks_this() || inside_lock_on_this(&visit.ancestors);
        let locked = explicit || model.locked_method(index);
        for role in roles(visit) {
            record(&mut counts[at], role, (explicit, locked, getter), method);
        }
    }
}

/// Counts one access: `held` is whether the lock is taken here, held at all, and in a getter.
fn record(count: &mut Counts, role: usize, held: (bool, bool, bool), method: &SyncMethod<'_>) {
    let (explicit, locked, getter) = held;
    if explicit {
        count.local_locks += 1;
    }
    if method.is_special() {
        return;
    }
    if locked {
        count.locked[role] += 1;
    } else {
        count.unlocked[role] += 1;
        if getter {
            count.getter += 1;
        }
    }
}

/// The name of the field that the expression is, as `f` or `this.f`.
fn reference(
    expression: &SyntaxNode,
    fields: &BTreeSet<String>,
    locals: &BTreeSet<String>,
) -> Option<String> {
    let written = text(expression);
    let qualified = written.strip_prefix("this.");
    let name = qualified.unwrap_or(&written);
    (fields.contains(name) && (qualified.is_some() || !locals.contains(name)))
        .then(|| name.to_owned())
}

/// Whether the method may be a getter, which SpotBugs lowers the report for. It is not one when
/// it certainly reads two fields of the class, writes one, or indexes an array.
fn possible_getter(model: &SyncModel<'_>, all: &[Visit<'_>], locals: &BTreeSet<String>) -> bool {
    let mut reads = 0;
    for visit in all {
        let parts = &visit.node.children;
        if parts.len() == INDEX_PARTS && parts[1].kind == "'['" {
            return false;
        }
        if reference(visit.node, &model.instance_fields, locals).is_some() {
            reads += 1;
            if roles(visit).contains(&WRITE) {
                return false;
            }
        }
    }
    reads < 2
}

/// How an access uses the field: read, write or null check.
fn roles(visit: &Visit<'_>) -> Vec<usize> {
    let Some(parent) = visit.ancestors.last().filter(|up| up.kind == EXPRESSION) else {
        return vec![READ];
    };
    let parts = &parent.children;
    let first = parts[0].span == visit.node.span;
    if parts.len() == BINARY {
        return binary_roles(parts, first);
    }
    let other = &parts[usize::from(first)];
    if parts.len() == UNARY && (other.kind == "'++'" || other.kind == "'--'") {
        return vec![READ, WRITE];
    }
    vec![READ]
}

fn binary_roles(parts: &[SyntaxNode], first: bool) -> Vec<usize> {
    let operator = parts[1].kind.as_str();
    if first && is_assignment(operator) {
        return if operator == "'='" {
            vec![WRITE]
        } else {
            vec![READ, WRITE]
        };
    }
    let compared = &parts[if first { 2 } else { 0 }];
    if (operator == "'=='" || operator == "'!='") && text(compared) == "null" {
        return vec![NULL];
    }
    vec![READ]
}

fn is_assignment(kind: &str) -> bool {
    kind.len() > 2
        && kind.starts_with('\'')
        && kind.ends_with("='")
        && !NOT_ASSIGNMENTS.contains(&kind)
}
