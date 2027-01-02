//! Uses of the JDK `Unsafe` classes: an import, a fully qualified name, or the bare name under a
//! wildcard import of the package that no other `Unsafe` of the file hides.
use crate::domain::checks::finder_checks::{FindBoxed, Hit, all_descendants};
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::{leaf_text, leaves, text};

const CLASSES: [&str; 2] = ["sun.misc.Unsafe", "jdk.internal.misc.Unsafe"];
const PACKAGES: [&str; 2] = ["sun.misc", "jdk.internal.misc"];
const UNSAFE: &str = "Unsafe";

fn tokens(node: &SyntaxNode) -> Vec<&str> {
    leaves(node).into_iter().map(leaf_text).collect()
}

/// What an import names: its words without `import`, `static` and `;`, joined.
fn imported(import: &SyntaxNode) -> (bool, String) {
    let words = tokens(import);
    let statically = words.contains(&"static");
    (statically, words.into_iter().filter(|w| !matches!(*w, "import" | "static" | ";")).collect())
}

fn declares_unsafe(root: &SyntaxNode) -> bool {
    all_descendants(root).into_iter().any(|n| {
        matches!(n.kind.as_str(), "classDeclaration" | "interfaceDeclaration" | "enumDeclaration" | "recordDeclaration")
            && n.children.iter().find(|c| c.kind == "identifier").is_some_and(|i| text(i) == UNSAFE)
    })
}

/// The imports of `Unsafe` and the uses of its fully qualified name or of the bare name under a
/// wildcard import of its package.
pub fn unsafe_class_use() -> FindBoxed {
    Box::new(|root, _| {
        let imports: Vec<&SyntaxNode> = all_descendants(root).into_iter().filter(|n| n.kind == "importDeclaration").collect();
        let mut hits = Vec::new();
        let (mut wildcard, mut hidden) = (false, declares_unsafe(root));
        for import in &imports {
            let (statically, name) = imported(import);
            let member_of_unsafe = CLASSES.iter().any(|c| name == *c || (statically && name.starts_with(&format!("{c}."))));
            if member_of_unsafe {
                hits.push(Hit::at(import.span));
            } else if !statically && PACKAGES.iter().any(|p| name == format!("{p}.*")) {
                wildcard = true;
            } else if !statically && name.ends_with(".Unsafe") {
                hidden = true;
            }
        }
        let inside_import = |leaf: &SyntaxNode| {
            imports.iter().any(|i| i.span.start_offset() <= leaf.span.start_offset() && leaf.span.end_offset() <= i.span.end_offset())
        };
        let all = leaves(root);
        for (at, leaf) in all.iter().enumerate() {
            if inside_import(leaf) {
                continue;
            }
            let qualified = CLASSES.iter().any(|class| {
                let words: Vec<&str> = class.split('.').flat_map(|w| [w, "."]).collect();
                let words = &words[..words.len() - 1];
                at + words.len() <= all.len()
                    && all[at..at + words.len()].iter().zip(words).all(|(l, w)| leaf_text(l) == *w)
                    && (at == 0 || leaf_text(all[at - 1]) != ".")
            });
            let bare = wildcard && !hidden && leaf_text(leaf) == UNSAFE && (at == 0 || leaf_text(all[at - 1]) != ".");
            if qualified || bare {
                hits.push(Hit::at(leaf.span));
            }
        }
        hits
    })
}
