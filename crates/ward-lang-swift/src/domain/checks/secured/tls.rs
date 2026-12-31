//! `swift-tls-verification-disabled`: a server trust accepted without an evaluation in the same
//! function, a guard that pins the leaf certificate, or a guard that calls a helper of the file that
//! evaluates it.

use super::{call, mentions, statements, walk};
use crate::domain::checks::trees::{child, compact, leaves, token};
use std::cell::OnceCell;
use std::collections::HashMap;
use ward_analysis_api::domain::ir::{Span, SyntaxNode};

const EVALUATIONS: [&str; 5] = [
    "SecTrustEvaluateWithError",
    "SecTrustEvaluate",
    "SecTrustEvaluateAsyncWithError",
    "SecTrustEvaluateAsync",
    "evaluate",
];

/// The calls that accept any certificate.
pub fn unverified_tls(root: &SyntaxNode) -> Vec<Span> {
    let mut found = Vec::new();
    let file = OnceCell::new();
    walk(root, &mut Vec::new(), &mut |node, path| {
        let Some(built) = call(node) else { return };
        let trust = match (built.callee.as_str(), built.arguments.as_slice()) {
            ("URLCredential", [(label, value)]) if label == "trust" => Some(compact(value)),
            ("DisabledTrustEvaluator", []) => None,
            _ => return,
        };
        let evaluated = path.iter().filter(|n| n.kind == "function_declaration").any(|function| {
            leaves(function).iter().any(|leaf| token(leaf).is_some_and(|t| EVALUATIONS.contains(&t)))
        });
        if !evaluated && !trust.is_some_and(|trust| checked(file.get_or_init(|| FileNames::of(root)), path, &trust)) {
            found.push(node.span);
        }
    });
    found
}

/// What the whole file declares, read once: every candidate asks for it.
#[derive(Default)]
struct FileNames<'a> {
    /// Each declaration of a name: whether a `let` declares it, and the functions around it.
    declared: HashMap<String, Vec<(bool, Vec<&'a SyntaxNode>)>>,
    /// Each function of a name: the type it is in, and whether it returns true only after an
    /// evaluation.
    functions: HashMap<String, Vec<(Option<&'a SyntaxNode>, &'a SyntaxNode)>>,
}

impl<'a> FileNames<'a> {
    fn of(root: &'a SyntaxNode) -> Self {
        let mut names = Self::default();
        walk(root, &mut Vec::new(), &mut |node, path| match node.kind.as_str() {
            "identifier_pattern" | "variable_name" | "local_parameter_name" => {
                let constant = path.iter().any(|n| n.kind == "constant_declaration");
                let functions = path.iter().copied().filter(|n| n.kind == "function_declaration").collect();
                names.declared.entry(compact(node)).or_default().push((constant, functions));
            }
            "function_declaration" => {
                if let Some(name) = child(node, "function_name") {
                    names.functions.entry(compact(name)).or_default().push((type_of(path), node));
                }
            }
            _ => {}
        });
        names
    }
}

/// The function a call is in, and the file, for the facts a proof needs.
struct Site<'a> {
    names: &'a FileNames<'a>,
    function: &'a SyntaxNode,
    path: &'a [&'a SyntaxNode],
    trust: &'a str,
}

/// Whether every way to the call passes a condition that proves the server.
fn checked<'a>(names: &'a FileNames<'a>, path: &'a [&'a SyntaxNode], trust: &'a str) -> bool {
    let Some(at) = path.iter().position(|n| n.kind == "function_declaration") else { return false };
    let site = Site { names, function: path[at], path, trust };
    if !bound_once(site.function, trust, None) {
        return false;
    }
    path.windows(2).skip(at).any(|pair| match pair[0].kind.as_str() {
        "statements" => statements(pair[0])
            .iter()
            .take_while(|s| !path.iter().any(|n| std::ptr::eq(*n, **s)))
            .filter_map(|s| child(s, "branch_statement").and_then(|b| child(b, "guard_statement")))
            .any(|guard| proves(&site, guard)),
        "if_statement" => {
            child(pair[0], "code_block").is_some_and(|then| std::ptr::eq(then, pair[1])) && proves(&site, pair[0])
        }
        _ => false,
    })
}

/// Whether `name` has one binding in the function, a `let` of `value` when given, and no assignment.
fn bound_once(function: &SyntaxNode, name: &str, value: Option<&str>) -> bool {
    let mut bindings = Vec::new();
    let mut assigned = false;
    walk(function, &mut Vec::new(), &mut |node, path| match node.kind.as_str() {
        "optional_binding_condition" | "pattern_initializer"
            if child(node, "pattern").is_some_and(|p| compact(p).split(':').next() == Some(name)) =>
        {
            let holder = if node.kind == "pattern_initializer" { path.iter().rev().nth(1).copied() } else { Some(node) };
            let constant = holder.is_some_and(|h| leaves(h).first().and_then(|l| token(l)) == Some("let"));
            let initial = child(node, "initializer").map(compact).unwrap_or_default();
            bindings.push(constant && value.is_none_or(|v| initial == format!("={v}")));
        }
        "parameter" if child(node, "local_parameter_name").is_some_and(|p| compact(p) == name) => {
            bindings.push(value.is_none());
        }
        "expression" => {
            assigned |= compact(node).strip_prefix(name).is_some_and(|r| r.starts_with('=') && !r.starts_with("=="));
        }
        _ => {}
    });
    !assigned && bindings == [true] && !rebound_by_pattern(function, name)
}

/// Whether a closure parameter, a loop or a `case` inside the function gives `name` another value.
fn rebound_by_pattern(function: &SyntaxNode, name: &str) -> bool {
    let holds = |node: &SyntaxNode| leaves(node).iter().any(|leaf| token(leaf) == Some(name));
    let binds = |node: &SyntaxNode| leaves(node).iter().any(|leaf| matches!(token(leaf), Some("let" | "var")));
    let mut rebound = false;
    walk(function, &mut Vec::new(), &mut |node, _| {
        rebound |= match node.kind.as_str() {
            "closure_signature" => holds(node),
            "for_in_statement" => child(node, "pattern").is_some_and(holds),
            "case_condition" | "case_label" => binds(node) && holds(node),
            // `let (trust, _) = other` and `(trust, _) = other`
            "pattern_initializer" | "optional_binding_condition" => {
                child(node, "pattern").is_some_and(|p| compact(p).starts_with('(') && holds(p))
            }
            "expression" => destructures(node, name),
            _ => false,
        };
    });
    rebound
}

/// Whether the expression assigns a tuple that holds `name`.
fn destructures(expression: &SyntaxNode, name: &str) -> bool {
    let written = compact(expression);
    let Some((targets, value)) = written.strip_prefix('(').and_then(|rest| rest.split_once(")=")) else { return false };
    !value.starts_with('=') && targets.split(['(', ')', ',', ':']).any(|target| target == name)
}

/// Whether the function itself gives `name` a value, which a bare call of the name would mean.
fn binds_locally(function: &SyntaxNode, name: &str) -> bool {
    let mut bound = false;
    walk(function, &mut Vec::new(), &mut |node, _| {
        bound |= matches!(node.kind.as_str(), "local_parameter_name" | "identifier_pattern") && compact(node) == name;
    });
    bound || rebound_by_pattern(function, name)
}

fn proves(site: &Site<'_>, branch: &SyntaxNode) -> bool {
    let Some(conditions) = child(branch, "condition_list") else { return false };
    conditions.children.iter().filter_map(|c| child(c, "expression")).any(|condition| {
        let text = compact(condition);
        pins(site, &text) || calls_evaluator(site, &text)
    })
}

/// `SecCertificateCopyData(leaf) as Data == constant`, the leaf taken from this trust.
fn pins(site: &Site<'_>, condition: &str) -> bool {
    let Some((leaf, reference)) = condition
        .strip_prefix("SecCertificateCopyData(")
        .and_then(|rest| rest.split_once(")asData=="))
    else {
        return false;
    };
    let name = reference.strip_prefix("Self.").or_else(|| reference.strip_prefix("self.")).unwrap_or(reference);
    let first = format!("SecTrustGetCertificateAtIndex({},0)", site.trust);
    !name.is_empty()
        && name.chars().all(|c| c.is_alphanumeric() || c == '_')
        && bound_once(site.function, leaf, Some(&first))
        && constant_of_the_file(site, name)
}

/// Whether `name` is a `let` of the file outside the function, and nothing else of that name is
/// declared.
fn constant_of_the_file(site: &Site<'_>, name: &str) -> bool {
    let declared = site.names.declared.get(name).map_or(&[][..], Vec::as_slice);
    matches!(declared, [(true, functions)] if !functions.iter().any(|f| std::ptr::eq(*f, site.function)))
}

/// A call, with the trust, of the one function of that name in the file, which returns true only
/// after an evaluation.
fn calls_evaluator(site: &Site<'_>, condition: &str) -> bool {
    let Some(name) = condition.strip_suffix(&format!("({})", site.trust)).or_else(|| {
        condition.strip_suffix(&format!(":{})", site.trust)).and_then(|c| c.rsplit_once('(')).map(|(n, _)| n)
    }) else {
        return false;
    };
    let name = match name.strip_prefix("self.") {
        Some(member) => member,
        None if binds_locally(site.function, name) => return false,
        None => name,
    };
    let [(owner, function)] = site.names.functions.get(name).map_or(&[][..], Vec::as_slice) else { return false };
    let visible = owner.is_none_or(|o| type_of(site.path).is_some_and(|c| std::ptr::eq(o, c)));
    visible && evaluates(function)
}

fn type_of<'a>(path: &[&'a SyntaxNode]) -> Option<&'a SyntaxNode> {
    path.iter().rev().find(|n| n.kind.ends_with("_body") && n.kind != "function_body").copied()
}

/// Whether a `Bool` function of one parameter returns true only when the evaluation of it did.
fn evaluates(function: &SyntaxNode) -> bool {
    let mut parameters = Vec::new();
    walk(function, &mut Vec::new(), &mut |node, _| {
        if node.kind == "parameter" {
            parameters.push(node);
        }
    });
    let [parameter] = parameters.as_slice() else { return false };
    let Some(local) = child(parameter, "local_parameter_name") else { return false };
    let returns_bool = child(function, "function_signature")
        .and_then(|s| child(s, "function_result"))
        .is_some_and(|r| compact(r) == "->Bool");
    let body = child(function, "function_body")
        .and_then(|b| child(b, "code_block"))
        .and_then(|b| child(b, "statements"));
    let unshadowed = bound_once(function, &compact(local), None);
    let Some(body) = body.filter(|_| returns_bool && unshadowed) else { return false };
    let evaluation = format!("SecTrustEvaluateWithError({},", compact(local));
    let lines = statements(body);
    for (index, statement) in lines.iter().enumerate() {
        if mentions(statement, "SecTrustSetExceptions") > 0 {
            return false;
        }
        let text = compact(statement);
        if let Some(rest) = text.strip_prefix("guard").and_then(|t| t.strip_prefix(&evaluation)) {
            return rest.split_once(')').is_some_and(|(_, after)| after == "else{returnfalse}");
        }
        let returned = text.strip_prefix("return").or_else(|| (lines.len() == 1 && index == 0).then_some(&*text));
        if let Some(rest) = returned.and_then(|r| r.strip_prefix(&evaluation)) {
            return rest.split_once(')').is_some_and(|(_, after)| {
                after.is_empty() || (after.starts_with("&&") && !after.contains("||") && !after.contains('?'))
            });
        }
        if mentions(statement, "return") > 0 {
            return false;
        }
    }
    false
}
