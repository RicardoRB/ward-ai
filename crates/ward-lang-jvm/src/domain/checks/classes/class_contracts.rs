//! Java checks on what a class must declare together: the reads of an input stream, the message
//! of a throwable, and the type check before the cast in `equals`.
use crate::domain::checks::javadoc::comment_tags::parameter_names;
use crate::domain::checks::jnodes::{holder_modifiers, imported, is_object, methods_of, parameter_types, resolves, type_text};
use crate::domain::checks::finder_checks::{FindBoxed, Hit, all_descendants};
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::{text, visits};

/// The simple name of the class a class declaration extends.
pub(crate) fn superclass(class: &SyntaxNode) -> Option<String> {
    let at = class.children.iter().position(|c| c.kind == "'extends'")?;
    let ty = class.children.get(at + 1).filter(|c| c.kind == "typeType")?;
    let written = type_text(ty);
    let bare = written.split('<').next().unwrap_or_default();
    Some(bare.rsplit('.').next().unwrap_or_default().to_owned())
}

fn method_named<'a>(class: &'a SyntaxNode, wanted: &str) -> Vec<&'a SyntaxNode> {
    methods_of(class).into_iter().filter(|m| m.child("identifier").is_some_and(|n| text(n) == wanted)).collect()
}

/// Whether the method of `class` is declared `native`: it has no body here and still reads.
fn native(class: &SyntaxNode, method: &SyntaxNode) -> bool {
    all_descendants(class)
        .into_iter()
        .filter(|member| member.kind == "classBodyDeclaration")
        .any(|member| {
            all_descendants(member).iter().any(|m| std::ptr::eq(*m, method))
                && holder_modifiers(member).iter().any(|m| m == "native")
        })
}

/// A class that extends `InputStream` and overrides `read()` but not `read(byte[], int, int)`.
pub fn input_stream_slow_multibyte_read() -> FindBoxed {
    Box::new(|root, _| {
        let certain = resolves(&imported(root), "InputStream", "java.io.InputStream");
        visits(root, &|k| k == "classDeclaration")
            .into_iter()
            .filter(|v| superclass(v.node).as_deref() == Some("InputStream"))
            .filter_map(|v| {
                // An abstract `read()` (no body, not `native`) reads nothing byte by byte: the subclass decides how it reads.
                let reads: Vec<usize> = method_named(v.node, "read")
                    .iter()
                    .filter(|m| m.child("methodBody").is_some_and(|body| body.child("block").is_some()) || native(v.node, m))
                    .map(|m| parameter_types(m).len())
                    .collect();
                let slow = reads.contains(&0) && !reads.contains(&3);
                let place = v.node.child("identifier")?.span;
                slow.then(|| if certain { Hit::at(place) } else { Hit::at(place).low() })
            })
            .collect()
    })
}

/// A throwable that overrides `toString()` instead of `getMessage()`.
pub fn override_throwable_to_string() -> FindBoxed {
    Box::new(|root, _| {
        let mut hits = Vec::new();
        for class in visits(root, &|k| k == "classDeclaration") {
            let Some(parent) = superclass(class.node) else { continue };
            let standard = matches!(parent.as_str(), "Exception" | "RuntimeException" | "Error" | "Throwable");
            if !standard && !parent.ends_with("Exception") && !parent.ends_with("Error") {
                continue;
            }
            for method in method_named(class.node, "toString").into_iter().filter(|m| parameter_types(m).is_empty()) {
                let place = method.child("identifier").map_or(method.span, |n| n.span);
                hits.push(if standard { Hit::at(place) } else { Hit::at(place).low() });
            }
        }
        hits
    })
}

fn is_cast_of(node: &SyntaxNode, parameter: &str) -> bool {
    node.kind == "expression"
        && node.children.first().is_some_and(|c| c.kind == "'('")
        && node.child("typeType").is_some()
        && node.children.last().is_some_and(|operand| operand.kind == "expression" && text(operand) == parameter)
}

fn checks_type(method: &SyntaxNode) -> bool {
    all_descendants(method).into_iter().any(|n| {
        n.children.iter().any(|c| c.kind == "'instanceof'")
            || (n.kind == "methodCall" && n.child("identifier").is_some_and(|i| text(i) == "getClass"))
    })
}

/// A cast of the argument of `equals(Object)` with no `instanceof` or `getClass()` check in the
/// method, which throws for an argument of another type instead of returning false.
pub fn equals_unsafe_cast() -> FindBoxed {
    Box::new(|root, _| {
        let mut hits = Vec::new();
        for class in visits(root, &|k| k == "classDeclaration" || k == "enumDeclaration" || k == "recordDeclaration") {
            for method in method_named(class.node, "equals") {
                let types = parameter_types(method);
                let names = parameter_names(method);
                let (Some(only), [parameter]) = (types.first(), names.as_slice()) else { continue };
                if types.len() == 1 && is_object(only) && !checks_type(method) {
                    hits.extend(
                        all_descendants(method).into_iter().filter(|n| is_cast_of(n, parameter)).map(|n| Hit::at(n.span)),
                    );
                }
            }
        }
        hits
    })
}
