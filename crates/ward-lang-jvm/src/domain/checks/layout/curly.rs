//! Java checks on braces and on self-recursive methods.
use crate::domain::checks::jnodes::{kid, kids};
use crate::domain::checks::finder_checks::{FindBoxed, Hit, all_descendants};
use std::collections::BTreeSet;
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::{
    COMMENT_KIND, leaf_text, leaves, spaced_text, text, visits,
};

const CLOSE: &str = "'}'";
const OPEN: &str = "'{'";
const BLOCK: &str = "block";
const STATEMENT: &str = "statement";
const METHOD: &str = "methodDeclaration";

/// A token of the file with the kind of the node that holds it.
struct Token<'a> {
    node: &'a SyntaxNode,
    parent: &'a str,
}

fn collect<'a>(node: &'a SyntaxNode, parent: &'a str, out: &mut Vec<Token<'a>>) {
    if node.children.is_empty() {
        if node.fields.contains_key("text") && node.kind != COMMENT_KIND {
            out.push(Token { node, parent });
        }
        return;
    }
    for child in &node.children {
        collect(child, &node.kind, out);
    }
}

fn tokens(root: &SyntaxNode) -> Vec<Token<'_>> {
    let mut out = Vec::new();
    collect(root, "", &mut out);
    out
}

fn before<'a>(all: &[Token<'a>], index: usize) -> Option<&'a SyntaxNode> {
    index.checked_sub(1).map(|i| all[i].node)
}

fn after<'a>(all: &[Token<'a>], index: usize) -> Option<&'a SyntaxNode> {
    all.get(index + 1).map(|t| t.node)
}

fn address(node: &SyntaxNode) -> usize {
    std::ptr::from_ref(node) as usize
}

fn closing_brace_of(child: &SyntaxNode) -> Option<&SyntaxNode> {
    let block = if child.kind == STATEMENT && !child.children.is_empty() {
        &child.children[0]
    } else {
        child
    };
    let last = block.children.last().filter(|_| block.kind == BLOCK)?;
    (last.kind == CLOSE).then_some(last)
}

fn starts_with_if_or_try(statement: &SyntaxNode) -> bool {
    statement
        .children
        .first()
        .is_some_and(|c| c.kind == "'if'" || c.kind == "'try'")
}

/// The closing braces of the blocks of `if`, `try`, `catch` and `finally` (by address).
fn closing_braces(root: &SyntaxNode) -> BTreeSet<usize> {
    visits(root, &|k| {
        matches!(k, STATEMENT | "catchClause" | "finallyBlock")
    })
    .into_iter()
    .map(|v| v.node)
    .filter(|n| n.kind != STATEMENT || starts_with_if_or_try(n))
    .flat_map(|n| {
        n.children
            .iter()
            .filter_map(closing_brace_of)
            .map(address)
            .collect::<Vec<_>>()
    })
    .collect()
}

/// An opening brace that is not on the line of the token before it.
pub fn left_curly(ignore_enums: bool) -> FindBoxed {
    Box::new(move |root, _| {
        let all = tokens(root);
        (0..all.len())
            .filter(|&i| all[i].node.kind == OPEN)
            .filter(|&i| {
                !matches!(
                    all[i].parent,
                    "arrayInitializer" | "elementValueArrayInitializer" | "annotationValue"
                ) && !(ignore_enums && all[i].parent == "enumDeclaration")
            })
            .filter(|&i| {
                before(&all, i).is_some_and(|b| b.span.end_line() != all[i].node.span.start_line())
            })
            .map(|i| Hit::at(all[i].node.span))
            .collect()
    })
}

/// A closing brace placed against the `same` or `alone` layout.
pub fn right_curly(alone: bool) -> FindBoxed {
    Box::new(move |root, _| {
        let closers = closing_braces(root);
        let all = tokens(root);
        (0..all.len())
            .filter(|&i| closers.contains(&address(all[i].node)))
            .filter(|&i| {
                let close = all[i].node;
                let Some(next) = after(&all, i) else {
                    return false;
                };
                let same_line = next.span.start_line() == close.span.end_line();
                if alone {
                    same_line && !matches!(next.kind.as_str(), "';'" | "')'" | "','" | "'}'")
                } else {
                    matches!(next.kind.as_str(), "'else'" | "'catch'" | "'finally'") && !same_line
                }
            })
            .map(|i| Hit::at(all[i].node.span))
            .collect()
    })
}

/// A closing brace that breaks the Google Java Style layout.
pub fn google_right_curly() -> FindBoxed {
    Box::new(|root, _| {
        let closers = closing_braces(root);
        let all = tokens(root);
        (0..all.len())
            .filter(|&i| closers.contains(&address(all[i].node)))
            .filter(|&i| {
                let close = all[i].node;
                let previous = before(&all, i);
                let empty = previous.is_some_and(|b| b.kind == OPEN);
                let shares_line =
                    previous.is_some_and(|b| b.span.end_line() == close.span.start_line());
                let breaks_after = after(&all, i).is_some_and(|n| {
                    matches!(n.kind.as_str(), "'else'" | "'catch'" | "'finally'" | "','")
                        && n.span.start_line() != close.span.end_line()
                });
                (!empty && shares_line) || breaks_after
            })
            .map(|i| Hit::at(all[i].node.span))
            .collect()
    })
}

fn declared_parameters(method: &SyntaxNode) -> Vec<String> {
    kids(method, "formalParameters")
        .into_iter()
        .flat_map(|list| {
            visits(list, &|k| {
                matches!(k, "formalParameter" | "lastFormalParameter")
            })
        })
        .filter_map(|v| leaves(v.node).last().map(|l| leaf_text(l).to_owned()))
        .collect()
}

fn declared_types(method: &SyntaxNode) -> Vec<String> {
    kids(method, "formalParameters")
        .into_iter()
        .flat_map(|list| visits(list, &|k| matches!(k, "formalParameter" | "lastFormalParameter")))
        .map(|v| kid(v.node, "typeType").map(text).unwrap_or_default())
        .collect()
}

const PRIMITIVES: [&str; 8] = [
    "int", "long", "short", "byte", "char", "float", "double", "boolean",
];

/// Whether `argument`, written as a literal, can never be passed for a parameter of `ty`: the
/// call then selects another overload, one that this class may inherit. Anything that is not a
/// plain literal, or a type that is not plainly incompatible, is left undecided.
fn literal_mismatch(argument: &str, ty: &str) -> bool {
    let numeric = ["int", "long", "short", "byte", "float", "double", "Integer", "Long", "Double"];
    let known = |t: &str| PRIMITIVES.contains(&t) || t == "String" || numeric.contains(&t);
    if !known(ty) {
        return false;
    }
    let text_literal = argument.starts_with('"') && argument.ends_with('"') && argument.len() >= 2;
    let flag = argument == "true" || argument == "false";
    let number = !argument.is_empty() && argument.chars().all(|c| c.is_ascii_digit());
    if text_literal {
        ty != "String"
    } else if flag {
        ty != "boolean"
    } else if number {
        ty == "String" || ty == "boolean"
    } else {
        false
    }
}

fn call_arguments(statement: &str, name: &str) -> Vec<String> {
    let open = format!("{name} ( ");
    let Some(start) = statement.find(&open) else {
        return Vec::new();
    };
    let mut arguments = Vec::new();
    let mut current = String::new();
    let mut depth = 1_i32;
    for token in statement[start + open.len()..].split(' ') {
        depth += i32::from(matches!(token, "(" | "[" | "{"));
        depth -= i32::from(matches!(token, ")" | "]" | "}"));
        if depth == 0 {
            break;
        }
        if depth == 1 && token == "," {
            arguments.push(std::mem::take(&mut current));
        } else {
            if !current.is_empty() {
                current.push(' ');
            }
            current.push_str(token);
        }
    }
    if !current.is_empty() {
        arguments.push(current);
    }
    arguments
}

fn is_varargs(method: &SyntaxNode) -> bool {
    kids(method, "formalParameters")
        .into_iter()
        .flat_map(leaves)
        .any(|l| leaf_text(l) == "...")
}

fn accepts(other: &SyntaxNode, count: usize) -> bool {
    let declared = declared_parameters(other).len();
    declared == count || (is_varargs(other) && count + 1 >= declared)
}

fn has_overload(ancestors: &[&SyntaxNode], method: &SyntaxNode, name: &str, count: usize) -> bool {
    let body = ancestors.iter().rfind(|a| {
        matches!(
            a.kind.as_str(),
            "classBody" | "interfaceBody" | "enumBodyDeclarations" | "recordBody"
        )
    });
    body.is_some_and(|body| {
        visits(body, &|k| k == METHOD)
            .into_iter()
            .map(|v| v.node)
            .filter(|other| !std::ptr::eq(*other, method))
            .filter(|other| kid(other, "identifier").map(text).as_deref() == Some(name))
            .any(|other| accepts(other, count))
    })
}

/// Whether the class around the method extends another class, whose overloads the call may select.
fn extends_class(ancestors: &[&SyntaxNode]) -> bool {
    ancestors
        .iter()
        .rfind(|a| a.kind == "classDeclaration")
        .is_some_and(|class| kid(class, "typeType").is_some())
}

/// Whether an argument is a call, `new` or cast, whose type the text does not tell: it may select
/// an overload that the superclass declares.
fn typed_by_call(argument: &str) -> bool {
    argument.contains('(')
}

fn reaches_itself(
    ancestors: &[&SyntaxNode],
    method: &SyntaxNode,
    name: &str,
    statement: &str,
) -> bool {
    let parameters = declared_parameters(method);
    let arguments = call_arguments(statement, name);
    let types = declared_types(method);
    arguments.len() == parameters.len()
        && (arguments == parameters
            || !(has_overload(ancestors, method, name, parameters.len())
                || (extends_class(ancestors) && arguments.iter().any(|a| typed_by_call(a)))
                || arguments
                .iter()
                .zip(&types)
                .any(|(argument, ty)| literal_mismatch(argument, ty))))
}

/// A method whose body starts by calling itself.
pub fn self_recursive_method() -> FindBoxed {
    Box::new(|root, _| {
        visits(root, &|k| k == METHOD)
            .into_iter()
            .filter(|v| {
                let name = kid(v.node, "identifier").map(text).unwrap_or_default();
                let body = kid(v.node, "methodBody")
                    .map(spaced_text)
                    .unwrap_or_default();
                !name.is_empty()
                    && (body.starts_with(&format!("{{ {name} ("))
                        || body.starts_with(&format!("{{ return {name} (")))
                    && reaches_itself(&v.ancestors, v.node, &name, &body)
            })
            .map(|v| Hit::at(v.node.span))
            .collect()
    })
}

/// Whether a statement, its tokens separated by a space, is only a call of `name`, returned or
/// not, on no receiver or on `this`, with arguments that hold no condition and no block.
fn is_whole_call(statement: &str, name: &str) -> bool {
    let value = statement.strip_prefix("return ").unwrap_or(statement);
    value
        .strip_prefix("this . ")
        .unwrap_or(value)
        .strip_prefix(name)
        .and_then(|call| call.strip_prefix(" ("))
        .and_then(|call| call.strip_suffix(") ;"))
        .is_some_and(|arguments| !arguments.contains([';', '{', '}', '?', '&', '|']))
}

/// A method whose whole body is an unconditional call to itself.
pub fn infinite_recursion() -> FindBoxed {
    Box::new(|root, _| {
        visits(root, &|k| k == METHOD)
            .into_iter()
            .filter_map(|v| {
                let name = kid(v.node, "identifier")
                    .map(text)
                    .filter(|n| !n.is_empty())?;
                let block = kid(kid(v.node, "methodBody")?, BLOCK)?;
                let statements = kids(block, "blockStatement");
                let [only] = statements.as_slice() else {
                    return None;
                };
                let written = spaced_text(only);
                (is_whole_call(&written, &name)
                    && reaches_itself(&v.ancestors, v.node, &name, &written))
                    .then(|| Hit::with(v.node.span, name))
            })
            .collect()
    })
}

/// A local assigned once and returned or thrown by the next statement.
pub fn variable_can_be_inlined() -> FindBoxed {
    Box::new(|root, _| {
        let mut found = Vec::new();
        for visit in visits(root, &|k| k == BLOCK) {
            let statements = kids(visit.node, "blockStatement");
            for pair in statements.windows(2) {
                let name = declared_name(pair[0]);
                let exits = ["return", "throw", "yield"]
                    .iter()
                    .any(|w| text(pair[1]) == format!("{w}{name};"));
                if !name.is_empty() && exits {
                    found.push(Hit::with(pair[0].span, name));
                }
            }
        }
        found
    })
}

fn declared_name(statement: &SyntaxNode) -> String {
    let Some(declaration) = kid(statement, "localVariableDeclaration") else {
        return String::new();
    };
    let inside = all_descendants(declaration);
    let declarators: Vec<&&SyntaxNode> = inside
        .iter()
        .filter(|n| n.kind == "variableDeclarator")
        .collect();
    let annotated = inside.iter().any(|n| n.kind == "annotation");
    match declarators.as_slice() {
        [only] if !annotated && only.children.iter().any(|c| c.kind == "'='") => {
            only.children.first().map(text).unwrap_or_default()
        }
        _ => String::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::is_whole_call;
    use ward_analysis_engine::domain::regex::Builtin;

    #[test]
    fn a_whole_call_is_what_the_pattern_of_the_name_matches() {
        let starts = ["", "return ", "this . ", "return this . ", "this . return ", "other . ", "return return "];
        let arguments = ["(", "( )", "( a )", "( a ) . b ( )", "( a ? b : c )", "( a && b )", "( a | b )", "( ( a ) )", "( () -> { } )"];
        let ends = ["", " ;", ";", " ; ;", " + 1 ;", " ; }"];
        let mut whole = 0;
        for name in ["go", "a$b", "é"] {
            let expected = Builtin::new(&format!(
                "^(?:return )?(?:this \\. )?\\Q{name}\\E \\([^;{{}}?&|]*\\) ;$"
            ));
            for start in starts {
                for list in arguments {
                    for end in ends {
                        for called in [name, "gone"] {
                            let statement = format!("{start}{called} {list}{end}");
                            let matched = expected.is_whole_match(&statement);
                            assert_eq!(is_whole_call(&statement, name), matched, "{statement}");
                            whole += usize::from(matched);
                        }
                    }
                }
            }
        }
        assert!(whole > 0);
    }
}
