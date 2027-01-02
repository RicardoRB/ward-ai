//! Dependency injection annotations and Guice modules.
use crate::domain::checks::node_readers::{identifier_span, classes};
use crate::domain::checks::jnodes::{
    field_names, holder_modifiers, imported, kid, kids, members_of, modifiers, simple_name,
};
use crate::domain::checks::members;
use crate::domain::checks::finder_checks::{FindBoxed, Hit, all_descendants};
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::{text, visits};

fn imports_any(root: &SyntaxNode, names: &[&str]) -> bool {
    let imports = imported(root);
    names.iter().any(|n| imports.contains(*n))
}

const INJECT_IMPORTS: [&str; 4] = [
    "javax.inject.Inject",
    "jakarta.inject.Inject",
    "javax.inject.*",
    "jakarta.inject.*",
];

/// A `final` field annotated `@Inject` (`javax` or `jakarta`), which the container cannot set.
pub fn javax_inject_on_final_field() -> FindBoxed {
    Box::new(|root, _| {
        let imported_inject = imports_any(root, &INJECT_IMPORTS);
        visits(root, &|k| k == members::FIELD)
            .into_iter()
            .filter(|v| {
                let written = modifiers(v);
                let injected = written.iter().any(|m| {
                    (imported_inject && m == "@Inject")
                        || m.starts_with("@javax.inject.Inject")
                        || m.starts_with("@jakarta.inject.Inject")
                });
                injected && written.iter().any(|m| m == "final")
            })
            .flat_map(|v| {
                all_descendants(v.node)
                    .into_iter()
                    .filter(|n| n.kind == "variableDeclaratorId")
                    .map(|n| Hit::with(n.span, text(n)))
                    .collect::<Vec<_>>()
            })
            .collect()
    })
}

fn annotated(holder: &SyntaxNode, annotation: &str) -> bool {
    holder_modifiers(holder).iter().any(|m| {
        let written = m.strip_prefix('@').unwrap_or("");
        simple_name(written.split('(').next().unwrap_or(written)) == annotation
    })
}

/// A class with a constructor marked `@Inject` and another marked `@AssistedInject`.
pub fn assisted_inject_and_inject() -> FindBoxed {
    Box::new(|root, _| {
        let assisted = imported(root).iter().any(|i| i.ends_with(".AssistedInject") || i.ends_with(".assistedinject.*"));
        if !assisted {
            return Vec::new();
        }
        classes(root)
            .into_iter()
            .filter(|class| {
                let constructors: Vec<_> = members_of(class)
                    .into_iter()
                    .filter(|m| m.node.kind == members::CONSTRUCTOR)
                    .collect();
                constructors.iter().any(|m| annotated(m.holder, "Inject"))
                    && constructors.iter().any(|m| annotated(m.holder, "AssistedInject"))
            })
            .map(|class| Hit::at(identifier_span(class)))
            .collect()
    })
}

/// A `@Provides` method that only returns its one parameter: `@Binds` says the same without code.
pub fn use_binds() -> FindBoxed {
    Box::new(|root, _| {
        if !imports_any(root, &["dagger.Provides", "dagger.*"]) {
            return Vec::new();
        }
        let mut hits = Vec::new();
        for class in all_classes_like(root) {
            for member in members_of(class) {
                let method = member.node;
                if method.kind != members::METHOD || !annotated(member.holder, "Provides") {
                    continue;
                }
                let params: Vec<String> = all_descendants(method)
                    .into_iter()
                    .filter(|n| n.kind == "formalParameter")
                    .filter_map(|p| kid(p, "variableDeclaratorId").map(text))
                    .collect();
                let statements: Vec<&SyntaxNode> = kid(method, "methodBody")
                    .and_then(|b| kid(b, "block"))
                    .map(|b| kids(b, "blockStatement"))
                    .unwrap_or_default();
                let returns_parameter = params.len() == 1
                    && statements.len() == 1
                    && text(statements[0]) == format!("return{};", params[0]);
                if returns_parameter {
                    hits.push(Hit::at(identifier_span(method)));
                }
            }
        }
        hits
    })
}

fn all_classes_like(root: &SyntaxNode) -> Vec<&SyntaxNode> {
    visits(root, &|k| k == "classDeclaration" || k == "interfaceDeclaration")
        .into_iter()
        .map(|v| v.node)
        .collect()
}

const MODULE_BASES: [&str; 4] = [
    "AbstractModule",
    "PrivateModule",
    "com.google.inject.AbstractModule",
    "com.google.inject.PrivateModule",
];

/// An instance field of a Guice module that is not `final`: a module is configuration, not state.
pub fn mutable_guice_module() -> FindBoxed {
    Box::new(|root, _| {
        if !imports_any(
            root,
            &["com.google.inject.AbstractModule", "com.google.inject.PrivateModule", "com.google.inject.*"],
        ) {
            return Vec::new();
        }
        let mut hits = Vec::new();
        for class in classes(root) {
            let module = kid(class, "'extends'").is_some()
                && kid(class, "typeType").is_some_and(|t| MODULE_BASES.contains(&text(t).as_str()));
            if !module {
                continue;
            }
            for member in members_of(class) {
                let written = holder_modifiers(member.holder);
                let mutable = member.node.kind == members::FIELD
                    && !written.iter().any(|m| m == "final" || m == "static");
                if mutable {
                    hits.extend(field_names(member.node).into_iter().map(|n| Hit::with(member.node.span, n)));
                }
            }
        }
        hits
    })
}
