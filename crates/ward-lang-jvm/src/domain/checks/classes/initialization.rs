//! The `static-initialization` check: classes of one file whose static initializers use each other.
use crate::domain::checks::jnodes::{holder_modifiers, kids, name};
use crate::domain::checks::members;
use crate::domain::checks::finder_checks::{FindBoxed, Hit};
use crate::domain::checks::written_names::starts_word;
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::{text, visits};

struct Class<'a> {
    node: &'a SyntaxNode,
    name: String,
    superclass: String,
    initializers: String,
}

impl Class<'_> {
    fn uses(&self, other: &Class<'_>) -> bool {
        let name = &other.name;
        [format!("new{name}("), format!("new{name}<"), format!("{name}.")]
            .iter()
            .any(|used| starts_word(&self.initializers, used))
    }
}

fn is_static_block(member: &SyntaxNode) -> bool {
    member.children.iter().any(|c| c.kind == "'static'")
        && member.children.iter().any(|c| c.kind == "block")
}

fn is_static_field(member: &SyntaxNode) -> bool {
    members::declaration(member).is_some_and(|d| d.kind == members::FIELD)
        && holder_modifiers(member).iter().any(|w| w == "static")
}

/// Removes every innermost `<...>` once.
fn erase_generics(written: &str) -> String {
    let mut out = String::new();
    let mut pending = String::new();
    let mut open = false;
    for c in written.chars() {
        match c {
            '<' => {
                out.push_str(&pending);
                pending = String::from("<");
                open = true;
            }
            '>' if open => {
                pending.clear();
                open = false;
            }
            _ if open => pending.push(c),
            _ => out.push(c),
        }
    }
    out.push_str(&pending);
    out
}

/// The simple name of a type written in source, without type arguments.
pub fn simple_name(written: &str) -> String {
    let erased = erase_generics(&erase_generics(written));
    erased.rsplit('.').next().unwrap_or(&erased).to_owned()
}

fn superclass(class: &SyntaxNode) -> String {
    class
        .children
        .windows(2)
        .find(|pair| pair[0].kind == "'extends'" && pair[1].kind == "typeType")
        .map(|pair| simple_name(&text(&pair[1])))
        .unwrap_or_default()
}

fn class_of(node: &SyntaxNode) -> Class<'_> {
    let initializers = kids(node, "classBody")
        .into_iter()
        .flat_map(|body| kids(body, members::MEMBER))
        .filter(|member| is_static_block(member) || is_static_field(member))
        .map(text)
        .collect();
    Class {
        node,
        name: name(node),
        superclass: superclass(node),
        initializers,
    }
}

/// A class whose static initializer uses another class that uses it back (`circular`), or uses
/// one of its own subclasses.
pub fn static_initialization(circular: bool) -> FindBoxed {
    Box::new(move |root, _| {
        let classes: Vec<Class<'_>> = visits(root, &|k| k == "classDeclaration")
            .into_iter()
            .map(|v| class_of(v.node))
            .collect();
        classes
            .iter()
            .enumerate()
            .filter(|(index, class)| {
                if circular {
                    classes[index + 1..]
                        .iter()
                        .any(|other| class.uses(other) && other.uses(class))
                } else {
                    classes
                        .iter()
                        .any(|other| class.name == other.superclass && class.uses(other))
                }
            })
            .map(|(_, class)| Hit::at(class.node.span))
            .collect()
    })
}
