//! `field-could-be-readonly`: a private instance field of a class that is not partial, whose
//! type is a reference type or a primitive, that is written only by an initializer or by the
//! constructors of its own class (as `x = v;` or `this.x = v;`, outside any lambda). It is never
//! passed by `ref` or `out`, and no other statement of the file assigns a name like it.

use crate::domain::syntax::tokens;
use crate::domain::syntax::{child, children, is_assignment, text};
use crate::domain::typed::{Member, TypeDecl, type_declarations};
use ward_analysis_api::domain::ir::{Span, SyntaxNode};
use crate::domain::syntax::TreeScan;

/// The scans of this module, by rule name.
pub(super) const SCANS: &[(&str, TreeScan)] = &[
    ("field-could-be-readonly", field_could_be_readonly),
];

/// Types whose value cannot change through a call on a `readonly` field.
const PRIMITIVES: [&str; 17] = ["bool", "byte", "sbyte", "short", "ushort", "int", "uint", "long", "ulong", "char", "float", "double", "decimal", "string", "object", "nint", "nuint"];
const COLLECTIONS: [&str; 9] = ["List", "Dictionary", "HashSet", "Queue", "Stack", "StringBuilder", "Task", "Lazy", "Random"];

/// A place that writes the name: where, whether its target is `x` or `this.x`, whether it is
/// inside a function expression.
struct Write {
    at: usize,
    plain: bool,
    deferred: bool,
}

#[must_use]
pub fn field_could_be_readonly(root: &SyntaxNode) -> Vec<Span> {
    let all = type_declarations(root);
    let mut found = Vec::new();
    for decl in all.iter().filter(|d| d.node.kind == "class_declaration" && !inside_partial(d, &all) && !text_has(d.node, "StructLayout")) {
        let own = own_types(&all);
        let constructors: Vec<Span> = decl.members.iter().filter(|m| m.body.kind == "constructor_declaration" && !m.mods.contains("static")).map(|m| m.body.span).collect();
        for field in decl.members.iter().filter(|m| plain_private_field(m, &own)) {
            let declarators = child(field.body, "variable_declarators").into_iter().flat_map(|l| children(l, "variable_declarator"));
            for declarator in declarators {
                let Some(name) = child(declarator, "identifier") else { continue };
                if could_be_readonly(root, &text(name), declarator, &constructors) {
                    found.push(name.span);
                }
            }
        }
    }
    found
}

fn text_has(node: &SyntaxNode, word: &str) -> bool {
    node.children.iter().any(|c| text(c).contains(word))
}

fn inside_partial(decl: &TypeDecl<'_>, all: &[TypeDecl<'_>]) -> bool {
    all.iter().any(|d| d.mods.contains("partial") && d.node.span.start_offset() <= decl.node.span.start_offset() && decl.node.span.end_offset() <= d.node.span.end_offset())
}

/// The names of the reference types the file declares.
fn own_types(all: &[TypeDecl<'_>]) -> Vec<String> {
    all.iter().filter(|d| matches!(d.node.kind.as_str(), "class_declaration" | "interface_declaration" | "record_declaration" | "delegate_declaration")).map(|d| d.name.clone()).collect()
}

fn plain_private_field(member: &Member<'_>, own: &[String]) -> bool {
    let hidden = !["public", "protected", "internal", "const", "static", "readonly", "volatile", "extern", "unsafe", "new"].iter().any(|m| member.mods.contains(*m));
    member.body.kind == "field_declaration" && hidden && !member.attributed && child(member.body, "type_").is_some_and(|t| safe_type(&text(t), own))
}

fn safe_type(written: &str, own: &[String]) -> bool {
    let bare = written.trim_end_matches('?');
    let word = bare.split('<').next().unwrap_or(bare);
    bare.ends_with(']') || PRIMITIVES.contains(&bare) || COLLECTIONS.contains(&word) || own.iter().any(|t| t == word) || (word.len() > 1 && word.starts_with('I') && word[1..].starts_with(char::is_uppercase))
}

fn could_be_readonly(root: &SyntaxNode, name: &str, declarator: &SyntaxNode, constructors: &[Span]) -> bool {
    let mut writes = Vec::new();
    find_writes(root, name, false, &mut writes);
    let initialized = declarator.children.iter().any(|c| text(c) == "=");
    let allowed = |w: &Write| w.plain && !w.deferred && constructors.iter().any(|c| c.start_offset() <= w.at && w.at <= c.end_offset());
    (initialized || !writes.is_empty()) && writes.iter().all(allowed)
}

fn find_writes(node: &SyntaxNode, name: &str, deferred: bool, found: &mut Vec<Write>) {
    let inside = deferred || crate::domain::typed::DEFERRED.contains(&node.kind.as_str());
    if is_assignment(node) {
        if let Some(plain) = target_form(&tokens(&node.children[0]), name) {
            found.push(Write { at: node.span.start_offset(), plain, deferred: inside });
        }
    } else if is_ref_argument(node, name) || is_step_of(node, name) {
        found.push(Write { at: node.span.start_offset(), plain: false, deferred: inside });
    }
    node.children.iter().for_each(|c| find_writes(c, name, inside, found));
}

fn is_ref_argument(node: &SyntaxNode, name: &str) -> bool {
    node.kind == "argument" && tokens(node).first().is_some_and(|t| t == "ref" || t == "out") && tokens(node).iter().any(|t| t == name)
}

fn is_step_of(node: &SyntaxNode, name: &str) -> bool {
    node.children.len() == 2 && matches!(tokens(node).as_slice(), [a, b] if (is_step(b) && a == name) || (is_step(a) && b == name))
}

fn is_step(token: &str) -> bool {
    token == "++" || token == "--"
}

/// `Some(true)` for `name` and `this.name`, `Some(false)` for any other target that ends in `name`.
fn target_form(target: &[String], name: &str) -> Option<bool> {
    match target {
        [only] if only == name => Some(true),
        [this, dot, last] if this == "this" && dot == "." && last == name => Some(true),
        [.., last] if last == name => Some(false),
        _ => None,
    }
}
