//! Writes to concurrent maps after a separate test.
use ward_analysis_engine::domain::regex::Builtin;
use crate::domain::checks::jnodes::{imported, kid, resolves};
use crate::domain::checks::finder_checks::{FindBoxed, Hit, all_descendants};
use std::collections::BTreeSet;
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::{text, visits};

fn regex(source: &str) -> Builtin {
    Builtin::new(source)
}

// ---- concurrent-sequence ----

const MAP: &str = "ConcurrentHashMap";

const QUALIFIED: &str = "java.util.concurrent.ConcurrentHashMap";

const CONDITION: usize = 2;

const BRANCH: usize = 4;

const CALL_PARTS: usize = 3;

fn declared_maps(root: &SyntaxNode) -> BTreeSet<String> {
    let imports = imported(root);
    let mut names = BTreeSet::new();
    for node in all_descendants(root) {
        if ![
            "fieldDeclaration",
            "localVariableDeclaration",
            "formalParameter",
        ]
        .contains(&node.kind.as_str())
        {
            continue;
        }
        let written = node
            .children
            .iter()
            .find(|c| c.kind == "typeType" || c.kind == "typeTypeOrVoid")
            .map(text)
            .unwrap_or_default();
        let bare = written.split('<').next().unwrap_or_default().to_owned();
        if bare == QUALIFIED || (bare == MAP && resolves(&imports, MAP, QUALIFIED)) {
            names.extend(
                all_descendants(node)
                    .into_iter()
                    .filter(|id| id.kind == "variableDeclaratorId")
                    .map(text),
            );
        }
    }
    names
}

fn map_test(maps: &BTreeSet<String>) -> Builtin {
    let quoted: Vec<String> = maps.iter().map(|m| format!("\\Q{m}\\E")).collect();
    let map = format!("(?:this\\.)?(?:{})", quoted.join("|"));
    regex(&format!(
        "^!?{map}\\.containsKey\\(.*\\)$|^{map}\\.get\\(.*\\)(?:==|!=)null$|^null(?:==|!=){map}\\.get\\(.*\\)$"
    ))
}

fn is_put_on(node: &SyntaxNode, maps: &BTreeSet<String>) -> bool {
    let parts = &node.children;
    node.kind == "expression"
        && parts.len() == CALL_PARTS
        && parts[1].kind == "'.'"
        && parts[2].kind == "methodCall"
        && kid(&parts[2], "identifier").is_some_and(|id| text(id) == "put")
        && maps.contains(
            text(&parts[0])
                .strip_prefix("this.")
                .unwrap_or(&text(&parts[0])),
        )
}

/// A `put` inside the branch of a test of the same concurrent map.
pub fn concurrent_sequence() -> FindBoxed {
    Box::new(|root, _| {
        let maps = declared_maps(root);
        if maps.is_empty() {
            return Vec::new();
        }
        let test = map_test(&maps);
        visits(root, &|k| k == "statement")
            .into_iter()
            .filter_map(|visit| {
                let parts = &visit.node.children;
                if parts.len() <= BRANCH
                    || parts[0].kind != "'if'"
                    || !test.is_whole_match(&text(&parts[CONDITION]))
                {
                    return None;
                }
                all_descendants(&parts[BRANCH])
                    .into_iter()
                    .find(|n| is_put_on(n, &maps))
                    .map(|n| Hit::at(n.children[2].span))
            })
            .collect()
    })
}
