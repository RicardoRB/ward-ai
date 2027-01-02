//! Static fields of EJBs.
use crate::domain::checks::jnodes::{holder_modifiers, kids, members_of, simple_name};
use crate::domain::checks::imports::import_declarations;
use crate::domain::checks::members;
use crate::domain::checks::finder_checks::{FindBoxed, Hit, all_descendants};
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::{text, visits};

// ---- static-ejb-field ----

const EJB_ANNOTATIONS: [&str; 4] = ["@Stateless", "@Stateful", "@Singleton", "@MessageDriven"];

const EJB_INTERFACES: [&str; 5] = [
    "SessionBean",
    "EJBHome",
    "EJBLocalObject",
    "EJBLocalHome",
    "EJBObject",
];

/// Whether the annotation `bare` (without `@` and arguments) names a dependency-injection
/// annotation, written qualified or imported from an `inject` package.
fn is_injection_annotation(root: &SyntaxNode, bare: &str) -> bool {
    let in_inject = |package: &str| package.rsplit('.').next() == Some("inject");
    match bare.rsplit_once('.') {
        Some((package, _)) => in_inject(package),
        None => import_declarations::declarations(root).iter().any(|import| {
            !import.is_static
                && if import.star {
                    in_inject(&import.name)
                } else {
                    import.name.rsplit('.').next() == Some(bare) && in_inject(import.parent())
                }
        }),
    }
}

fn is_ejb(root: &SyntaxNode, class: &SyntaxNode, ancestors: &[&SyntaxNode]) -> bool {
    let annotated = ancestors
        .iter()
        .rev()
        .find(|a| a.kind == "classBodyDeclaration" || a.kind == "typeDeclaration")
        .is_some_and(|wrapper| {
            holder_modifiers(wrapper).iter().any(|a| {
                let bare = &a.split('(').next().unwrap_or(a)[1.min(a.len())..];
                EJB_ANNOTATIONS.contains(&format!("@{}", simple_name(bare)).as_str())
                    && !is_injection_annotation(root, bare)
            })
        });
    annotated
        || kids(class, "typeList")
            .into_iter()
            .flat_map(all_descendants)
            .filter(|n| n.kind == "identifier")
            .any(|n| EJB_INTERFACES.contains(&text(n).as_str()))
}

/// A static non-final field of an EJB.
pub fn static_ejb_field() -> FindBoxed {
    Box::new(|root, _| {
        let mut hits = Vec::new();
        for visit in visits(root, &|k| k == "classDeclaration") {
            if !is_ejb(root, visit.node, &visit.ancestors) {
                continue;
            }
            hits.extend(
                members_of(visit.node)
                    .into_iter()
                    .filter(|m| m.node.kind == members::FIELD)
                    .filter(|m| {
                        let modifiers = holder_modifiers(m.holder);
                        modifiers.iter().any(|x| x == "static")
                            && !modifiers.iter().any(|x| x == "final")
                    })
                    .map(|m| Hit::at(m.node.span)),
            );
        }
        hits
    })
}
