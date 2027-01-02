//! Executors that never run and locks nobody else can hold.
use crate::domain::tree_shapes::ASSIGNMENT_PARTS;
use crate::domain::checks::jnodes::members_of;
use crate::domain::checks::members;
use crate::domain::checks::finder_checks::{FindBoxed, Hit, all_descendants};
use std::collections::BTreeSet;
use std::sync::LazyLock;
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::{text, visits};
use ward_analysis_engine::domain::regex::Builtin;

const CLASS: &str = "classDeclaration";

fn pattern(source: &str) -> Builtin {
    Builtin::new(source)
}

/// The first release whose `ScheduledThreadPoolExecutor` starts a worker for a task when it has
/// no core thread.
const ON_DEMAND_WORKERS: usize = 9;

/// `new ScheduledThreadPoolExecutor(0...)` in a project known to run on a release before 9, where
/// the pool never starts a worker and so never runs a task.
pub fn scheduled_pool_without_core_threads(release: usize) -> FindBoxed {
    let creation = pattern(r"^new\s*(java\.util\.concurrent\.)?ScheduledThreadPoolExecutor\(\s*0\s*[,)]");
    Box::new(move |root, _| {
        if release == 0 || release >= ON_DEMAND_WORKERS {
            return Vec::new();
        }
        visits(root, &|k| k == "expression")
            .into_iter()
            .filter(|v| creation.is_match(&text(v.node)))
            .map(|v| Hit::at(v.node.span))
            .collect()
    })
}

/// The creation of a boxed primitive.
static NEW_BOXED: LazyLock<Builtin> = LazyLock::new(|| {
    pattern(
        "^new(?:java\\.lang\\.)?(?:Integer|Long|Short|Byte|Character|Float|Double|Boolean)\\(",
    )
});

fn boxed_fields(class: &SyntaxNode) -> BTreeSet<String> {
    members_of(class)
        .into_iter()
        .filter(|m| m.node.kind == members::FIELD)
        .flat_map(|m| all_descendants(m.holder))
        .filter(|n| n.kind == "variableDeclarator" && n.children.len() == ASSIGNMENT_PARTS)
        .filter(|n| NEW_BOXED.is_match(&text(&n.children[2])))
        .map(|n| text(&n.children[0]))
        .collect()
}

/// A `synchronized` block whose lock is a boxed primitive created with `new`.
pub fn unshared_boxed_lock() -> FindBoxed {
    Box::new(|root, _| {
        visits(root, &|k| k == CLASS)
            .into_iter()
            .flat_map(|v| {
                let fields = boxed_fields(v.node);
                if fields.is_empty() {
                    return Vec::new();
                }
                all_descendants(v.node)
                    .into_iter()
                    .filter(|n| {
                        n.kind == "statement"
                            && n.children.len() > 2
                            && n.children[0].kind == "'synchronized'"
                    })
                    .filter(|n| {
                        let lock = text(&n.children[2]);
                        fields.contains(lock.strip_prefix("this.").unwrap_or(&lock))
                    })
                    .map(|n| Hit::at(n.span))
                    .collect()
            })
            .collect()
    })
}
