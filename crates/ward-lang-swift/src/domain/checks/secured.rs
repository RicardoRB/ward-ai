//! Calls that are unsafe as they stand and safe once the code around them has secured them: a cookie
//! that is marked secure before it is used, an unarchiver that is restricted before it decodes, and a
//! server trust that is pinned or evaluated before it is accepted. A call is reported unless the
//! syntax proves it on every path.

mod tls;

pub use tls::unverified_tls;

use super::trees::{child, compact, leaves, token};
use ward_analysis_api::domain::ir::{Span, SyntaxNode};

/// A call with its callee as written and its arguments, each with its label and its value.
struct Call<'a> {
    callee: String,
    arguments: Vec<(String, &'a SyntaxNode)>,
}

fn call(node: &SyntaxNode) -> Option<Call<'_>> {
    let [callee, clause] = node.children.as_slice() else { return None };
    if node.kind != "postfix_expression" || clause.kind != "function_call_argument_clause" {
        return None;
    }
    let list = child(clause, "function_call_argument_list").unwrap_or(clause);
    let arguments = list
        .children
        .iter()
        .filter(|c| c.kind == "function_call_argument")
        .map(|argument| {
            let label = child(argument, "label_identifier").map(compact).unwrap_or_default();
            (label, argument.children.last().unwrap_or(argument))
        })
        .collect();
    Some(Call { callee: compact(callee), arguments })
}

/// Runs `seen` on every node with its ancestors, the root first.
fn walk<'a>(node: &'a SyntaxNode, path: &mut Vec<&'a SyntaxNode>, seen: &mut impl FnMut(&'a SyntaxNode, &[&'a SyntaxNode])) {
    seen(node, path);
    path.push(node);
    for c in &node.children {
        walk(c, path, seen);
    }
    path.pop();
}

/// The times `name` is written below `node`, in code or in an interpolation.
fn mentions(node: &SyntaxNode, name: &str) -> usize {
    leaves(node)
        .iter()
        .filter_map(|leaf| token(leaf))
        .filter(|text| {
            *text == name
                || (text.contains("\\(") && text.split(|c: char| !(c.is_alphanumeric() || c == '_')).any(|w| w == name))
        })
        .count()
}

/// The target and the value of a statement that is one plain assignment.
fn assignment(statement: &SyntaxNode) -> Option<(String, String)> {
    let expression = child(statement, "expression")?;
    let [target, rest] = expression.children.as_slice() else { return None };
    let value = compact(rest).strip_prefix('=').filter(|v| !v.starts_with('='))?.to_owned();
    Some((compact(target), value))
}

/// The name that `call` initializes in a `let` or `var` of a body, with the statements after it.
fn bound<'a>(call: &SyntaxNode, path: &[&'a SyntaxNode]) -> Option<(String, Vec<&'a SyntaxNode>)> {
    let at = path.iter().rposition(|n| n.kind == "statement")?;
    let statement = path[at];
    let list = path[..at].iter().rposition(|n| n.kind == "statements")?;
    path[..list].iter().any(|n| n.kind == "code_block" || n.kind.contains("closure")).then_some(())?;
    let declaration = path[at..].iter().find(|n| n.kind == "pattern_initializer")?;
    let initializer = child(declaration, "initializer")?;
    (compact(initializer) == format!("={}", compact(call))).then_some(())?;
    let name = compact(child(declaration, "pattern")?);
    let all = statements(path[list]);
    let index = all.iter().position(|s| std::ptr::eq(*s, statement))?;
    Some((name, all[index + 1..].to_vec()))
}

fn statements(list: &SyntaxNode) -> Vec<&SyntaxNode> {
    let mut found = Vec::new();
    for c in &list.children {
        if c.kind == "statement" {
            found.push(c);
        } else {
            found.extend(statements(c));
        }
    }
    found
}

/// Whether `rest` sets `name.property` to true before anything else reads `name`, and `after`
/// accepts every later statement that mentions it.
fn secured(rest: &[&SyntaxNode], name: &str, property: &str, after: impl Fn(&SyntaxNode) -> bool) -> bool {
    let wanted = format!("{name}.{property}");
    let mut set = false;
    for statement in rest {
        if mentions(statement, name) == 0 {
            continue;
        }
        match assignment(statement) {
            Some((target, value)) if target == wanted => {
                if value != "true" {
                    return false;
                }
                set = true;
            }
            Some((target, _)) if !set && target.strip_prefix(name).is_some_and(|t| t.starts_with('.')) => {
                if mentions(statement, name) > 1 {
                    return false;
                }
            }
            _ if set && after(statement) => {}
            _ => return false,
        }
    }
    set
}

/// `swift-cookie-missing-secure`: a cookie that is built without its secure mark and is not marked
/// before it is used.
pub fn cookie_missing_secure(root: &SyntaxNode) -> Vec<Span> {
    let mut found = Vec::new();
    walk(root, &mut Vec::new(), &mut |node, path| {
        let Some(built) = call(node) else { return };
        let written = |word: &str| leaves(node).iter().any(|leaf| token(leaf) == Some(word));
        let insecure = match (built.callee.as_str(), built.arguments.as_slice()) {
            ("HTTPCookie", [(label, value)]) => {
                label == "properties" && compact(value).starts_with('[') && !written("secure")
            }
            ("HTTPCookies.Value", _) => !written("isSecure") && !marked_later(node, path),
            _ => false,
        };
        if insecure {
            found.push(node.span);
        }
    });
    found
}

fn marked_later(node: &SyntaxNode, path: &[&SyntaxNode]) -> bool {
    bound(node, path).is_some_and(|(name, rest)| {
        secured(&rest, &name, "isSecure", |statement| {
            // Nothing may take the mark away again.
            assignment(statement).is_some_and(|(target, value)| target == format!("{name}.isSecure") && value == "true")
                || !leaves(statement).iter().any(|leaf| token(leaf).is_some_and(|t| t == "isSecure" || t == "&"))
        })
    })
}

/// `swift-untrusted-deserialization`: an unarchiving call that creates objects of any class.
pub fn untrusted_deserialization(root: &SyntaxNode) -> Vec<Span> {
    let mut found = Vec::new();
    walk(root, &mut Vec::new(), &mut |node, path| {
        if node.kind != "postfix_expression" {
            return;
        }
        let unrestricted = call(node).is_some_and(|built| {
            built.callee == "NSKeyedUnarchiver"
                && matches!(built.arguments.as_slice(), [(label, _)] if label == "forReadingWith")
                && !restricted_later(node, path)
        });
        if unrestricted || unarchives_anything(node, path) {
            found.push(node.span);
        }
    });
    found
}

/// A member that unarchives any class: of Foundation's unarchivers, or called as theirs are.
fn unarchives_anything(node: &SyntaxNode, path: &[&SyntaxNode]) -> bool {
    let [receiver, dot, member] = node.children.as_slice() else { return false };
    if token(dot) != Some(".") {
        return false;
    }
    match compact(member).as_str() {
        "unarchiveTopLevelObjectWithData" => true,
        "unarchiveObject" => {
            let receiver = compact(receiver);
            receiver.ends_with("NSKeyedUnarchiver")
                || receiver.ends_with("NSUnarchiver")
                || path.last().and_then(|parent| call(parent)).is_some_and(|c| {
                    c.arguments.first().is_some_and(|(label, _)| label == "with" || label == "withFile")
                })
        }
        _ => false,
    }
}

/// Whether the unarchiver requires secure coding before it is used and then only decodes classes the
/// code names.
fn restricted_later(node: &SyntaxNode, path: &[&SyntaxNode]) -> bool {
    bound(node, path).is_some_and(|(name, rest)| {
        secured(&rest, &name, "requiresSecureCoding", |statement| {
            let mut safe = 0;
            walk(statement, &mut Vec::new(), &mut |inner, _| {
                safe += usize::from(call(inner).is_some_and(|c| decodes_named_classes(&c, &name)));
            });
            mentions(statement, &name) == safe
        })
    })
}

fn decodes_named_classes(call: &Call<'_>, name: &str) -> bool {
    let Some(method) = call.callee.strip_prefix(name).and_then(|rest| rest.strip_prefix('.')) else { return false };
    if call.arguments.iter().any(|(_, value)| mentions(value, name) > 0) {
        return false;
    }
    let named = |class: &str| {
        class.strip_suffix(".self").is_some_and(|c| !matches!(c.rsplit('.').next(), Some("NSObject" | "AnyObject")))
    };
    match method {
        "finishDecoding" | "containsValue" | "decodeBool" | "decodeInteger" | "decodeInt32" | "decodeInt64"
        | "decodeFloat" | "decodeDouble" => true,
        "decodeObject" => call.arguments.first().is_some_and(|(label, value)| {
            let classes = compact(value);
            let listed = classes.strip_prefix('[').and_then(|c| c.strip_suffix(']'));
            label == "of" && listed.unwrap_or(&classes).split(',').all(named)
        }),
        _ => false,
    }
}
