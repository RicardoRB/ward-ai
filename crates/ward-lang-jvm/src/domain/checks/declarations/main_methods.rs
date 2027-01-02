//! `main` methods.
use crate::domain::checks::jnodes::{kid, modifiers};
use crate::domain::checks::finder_checks::{FindBoxed, Hit};
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::{Visit, text, visits};

fn takes_string_array(method: &SyntaxNode) -> bool {
    let Some(parameters) = kid(method, "formalParameters") else {
        return false;
    };
    let Some(only) = kid(parameters, "formalParameter") else {
        return false;
    };
    let spelled = text(only);
    let spelled = spelled.strip_prefix("final").unwrap_or(&spelled);
    let spelled = spelled.strip_prefix("java.lang.").unwrap_or(spelled);
    spelled.starts_with("String") && (spelled.contains("[]") || spelled.contains("..."))
}

/// Whether the `main` method of `visit` starts a Spring application: its class carries
/// `@SpringBootApplication`, or its body names `SpringApplication` (`run`, `from`, the builder).
/// Such a method is the entry point of the application, not a leftover.
fn starts_application(visit: &Visit<'_>) -> bool {
    text(visit.node).contains("SpringApplication")
        || visit.ancestors.iter().any(|holder| {
            holder.children.iter().any(|child| {
                matches!(child.kind.as_str(), "modifier" | "classOrInterfaceModifier")
                    && text(child).starts_with("@SpringBootApplication")
            })
        })
}

/// A `public static void main(String[])` method that does not start a Spring application.
pub fn main_method() -> FindBoxed {
    Box::new(|root, _| {
        visits(root, &|k| k == "methodDeclaration")
            .into_iter()
            .filter(|v| !starts_application(v))
            .filter(|v| kid(v.node, "identifier").is_some_and(|n| text(n) == "main"))
            .filter(|v| kid(v.node, "typeTypeOrVoid").is_some_and(|t| text(t) == "void"))
            .filter(|v| {
                let held = modifiers(v);
                ["public", "static"].iter().all(|m| held.iter().any(|h| h == m))
            })
            .filter(|v| takes_string_array(v.node))
            .map(|v| Hit::at(v.node.span))
            .collect()
    })
}
