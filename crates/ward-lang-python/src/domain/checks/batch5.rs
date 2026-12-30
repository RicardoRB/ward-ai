//! Calls against signatures, class hierarchies, method bodies and class limits.
use crate::domain::syntax::{ASSIGNMENT_PARTS, THREE_PARTS};
use super::helpers::{defined_name, has_bases, method, module_definitions, of_kinds, single_base};
use super::support::{FindBoxed, Hit, Pattern, java_pattern};
use std::collections::BTreeSet;
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::{leaves, text, visits};

// ---- signatures read from the tree ----

struct Signature {
    positional: Vec<String>,
    keyword_only: BTreeSet<String>,
    varargs: bool,
    kwargs: bool,
}

fn parameter_nodes(definition: &SyntaxNode) -> Vec<&SyntaxNode> {
    definition
        .children
        .iter()
        .filter(|p| p.kind == "parameters")
        .flat_map(|p| p.children.iter().filter(|l| l.kind == "typedargslist"))
        .flat_map(|l| l.children.iter())
        .collect()
}

fn is_parameter(part: &SyntaxNode) -> bool {
    part.kind == "tfpdef" || part.kind == "vfpdef"
}

fn read_signature(definition: &SyntaxNode, method_form: bool) -> Option<Signature> {
    let mut found = Signature {
        positional: Vec::new(),
        keyword_only: BTreeSet::new(),
        varargs: false,
        kwargs: false,
    };
    let (mut after_star, mut star_name, mut double_name) = (false, false, false);
    for part in parameter_nodes(definition) {
        let word = text(part);
        match word.as_str() {
            "/" => return None,
            "*" => {
                after_star = true;
                star_name = true;
            }
            "**" => double_name = true,
            "," => star_name = false,
            _ if is_parameter(part) => {
                let name = text(&part.children[0]);
                if double_name {
                    found.kwargs = true;
                    double_name = false;
                } else if star_name {
                    found.varargs = true;
                    star_name = false;
                } else if after_star {
                    found.keyword_only.insert(name);
                } else {
                    found.positional.push(name);
                }
            }
            _ => {}
        }
    }
    if method_form {
        if found.positional.is_empty() {
            return None;
        }
        found.positional.remove(0);
    }
    Some(found)
}

fn signature_of(definition: &SyntaxNode) -> Option<Signature> {
    if definition.kind == "funcdef" {
        return read_signature(definition, false);
    }
    if has_bases(definition) {
        return None;
    }
    method(definition, "__init__").and_then(|init| read_signature(init, true))
}

impl Signature {
    fn accepts(&self, keyword: &str) -> bool {
        self.kwargs
            || self.positional.iter().any(|p| p == keyword)
            || self.keyword_only.contains(keyword)
    }

    fn filled_by_position(&self, keyword: &str, given: usize) -> bool {
        self.positional.iter().take(given).any(|p| p == keyword)
    }
}

struct Arguments {
    positional: usize,
    keywords: Vec<String>,
    unpacks: bool,
}

fn callee_name(call: &SyntaxNode) -> Option<String> {
    let [atom, trailer] = call.children.as_slice() else {
        return None;
    };
    let named = atom.kind == "atom" && atom.children.len() == 1 && atom.children[0].kind == "name";
    let opens =
        trailer.kind == "trailer" && trailer.children.first().is_some_and(|t| text(t) == "(");
    (named && opens).then(|| text(&atom.children[0]))
}

fn call_arguments(call: &SyntaxNode) -> Arguments {
    let mut found = Arguments {
        positional: 0,
        keywords: Vec::new(),
        unpacks: false,
    };
    for list in call.children[1]
        .children
        .iter()
        .filter(|p| p.kind == "arglist")
    {
        for argument in list
            .children
            .iter()
            .filter(|a| a.kind == "argument" && !a.children.is_empty())
        {
            let parts = &argument.children;
            let first = text(&parts[0]);
            if first == "*" || first == "**" {
                found.unpacks = true;
            } else if parts.len() == ASSIGNMENT_PARTS && text(&parts[1]) == "=" {
                found.keywords.push(first);
            } else {
                found.positional += 1;
            }
        }
    }
    found
}

/// A call of a module-level function or class that its signature rejects in the way `problem`
/// names, or `None` when the problem is unknown.
pub fn call_signature(problem: &str) -> Option<FindBoxed> {
    let problem = problem.to_owned();
    [
        "too-many-positional",
        "unexpected-keyword",
        "redundant-keyword",
    ]
    .contains(&problem.as_str())
    .then(|| {
        Box::new(move |root: &SyntaxNode, _: &_| {
            let definitions = module_definitions(root);
            of_kinds(root, &["atom_expr"])
                .into_iter()
                .filter(|visit| {
                    let Some(definition) =
                        callee_name(visit.node).and_then(|name| definitions.get(&name).copied())
                    else {
                        return false;
                    };
                    let arguments = call_arguments(visit.node);
                    signature_of(definition).is_some_and(|sig| {
                        !arguments.unpacks && signature_violated(&problem, &sig, &arguments)
                    })
                })
                .map(|visit| Hit::at(visit.node.span))
                .collect()
        }) as FindBoxed
    })
}

fn signature_violated(problem: &str, signature: &Signature, arguments: &Arguments) -> bool {
    match problem {
        "too-many-positional" => {
            !signature.varargs && arguments.positional > signature.positional.len()
        }
        "unexpected-keyword" => arguments.keywords.iter().any(|k| !signature.accepts(k)),
        _ => arguments
            .keywords
            .iter()
            .any(|k| signature.filled_by_position(k, arguments.positional)),
    }
}

// ---- class hierarchy ----

struct Parameters {
    positional: Vec<String>,
    varargs: bool,
    defaults: usize,
}

fn parameters_of(definition: &SyntaxNode) -> Parameters {
    let mut found = Parameters {
        positional: Vec::new(),
        varargs: false,
        defaults: 0,
    };
    let mut after_star = false;
    for part in parameter_nodes(definition) {
        let word = text(part);
        if word == "*" {
            after_star = true;
            found.varargs = true;
        } else if word == "=" && !after_star {
            found.defaults += 1;
        } else if is_parameter(part) && !after_star {
            found.positional.push(text(&part.children[0]));
        }
    }
    found
}

fn last_child_text(definition: &SyntaxNode) -> String {
    definition.children.last().map(text).unwrap_or_default()
}

static FINAL_DECORATOR: Pattern = Pattern::new(|| java_pattern("(?s)^@(typing\\.)?final(?!\\w).*"));

fn final_classes(root: &SyntaxNode) -> BTreeSet<String> {
    of_kinds(root, &["classdef"])
        .into_iter()
        .filter(|v| {
            v.parent()
                .is_some_and(|p| p.kind == "decorated" && FINAL_DECORATOR.is_whole_match(&text(p)))
        })
        .filter_map(|v| defined_name(v.node))
        .collect()
}

fn super_init(child_class: &SyntaxNode, base: &SyntaxNode) -> Option<Hit> {
    let init = method(child_class, "__init__")?;
    (method(base, "__init__").is_some() && !last_child_text(init).contains("__init__("))
        .then(|| Hit::at(init.span))
}

/// Methods that no caller reaches through the base's interface, so a different signature is no
/// substitution problem.
const CONSTRUCTORS: [&str; 4] = ["__init__", "__new__", "__init_subclass__", "__post_init__"];

fn signature_differs(child_class: &SyntaxNode, base: &SyntaxNode) -> Vec<Hit> {
    visits(child_class, &|k| k == "funcdef")
        .into_iter()
        .filter(|v| !v.ancestors.iter().any(|a| a.kind == "funcdef"))
        .filter(|v| {
            let name = defined_name(v.node).unwrap_or_default();
            !CONSTRUCTORS.contains(&name.as_str())
                && method(base, &name).is_some_and(|overridden| {
                    let (mine, theirs) = (parameters_of(v.node), parameters_of(overridden));
                    mine.positional == theirs.positional
                        && !mine.varargs
                        && mine.defaults < theirs.defaults
                })
        })
        .map(|v| Hit::at(v.node.span))
        .collect()
}

/// A class that breaks its only base in the way `problem` names, or `None` when the problem is
/// unknown.
pub fn class_hierarchy(problem: &str) -> Option<FindBoxed> {
    let problem = problem.to_owned();
    [
        "super-init-not-called",
        "signature-differs",
        "subclassed-final",
    ]
    .contains(&problem.as_str())
    .then(|| {
        Box::new(move |root: &SyntaxNode, _: &_| {
            let definitions = module_definitions(root);
            let finals = if problem == "subclassed-final" {
                final_classes(root)
            } else {
                BTreeSet::new()
            };
            let mut found = Vec::new();
            for class in definitions.values().filter(|d| d.kind == "classdef") {
                let Some(base_name) = single_base(class) else {
                    continue;
                };
                if problem == "subclassed-final" {
                    if finals.contains(&base_name) {
                        found.push(Hit::at(class.span));
                    }
                } else if let Some(base) =
                    definitions.get(&base_name).filter(|b| b.kind == "classdef")
                {
                    if problem == "super-init-not-called" {
                        found.extend(super_init(class, base));
                    } else {
                        found.extend(signature_differs(class, base));
                    }
                }
            }
            found
        }) as FindBoxed
    })
}

// ---- method bodies ----

fn nested_scope(ancestors: &[&SyntaxNode]) -> bool {
    ancestors
        .iter()
        .skip(1)
        .any(|a| matches!(a.kind.as_str(), "funcdef" | "classdef" | "lambdef"))
}

fn returns_value(function: &SyntaxNode) -> bool {
    visits(function, &|k| k == "return_stmt")
        .into_iter()
        .filter(|v| !nested_scope(&v.ancestors))
        .any(|v| {
            let source = text(v.node);
            let value = source
                .trim()
                .strip_prefix("return")
                .unwrap_or_default()
                .trim();
            !value.is_empty() && value != "None"
        })
}

fn delegates_only(function: &SyntaxNode) -> bool {
    let parameters = parameters_of(function);
    if parameters.varargs || parameters.positional.is_empty() {
        return false;
    }
    // An annotated parameter re-declares the parent's signature, which narrows it.
    let annotated = parameter_nodes(function)
        .into_iter()
        .any(|p| is_parameter(p) && p.children.iter().any(|c| c.children.is_empty() && text(c) == ":"));
    if annotated {
        return false;
    }
    let name = defined_name(function).unwrap_or_default();
    let plain = format!("super().{name}({})", parameters.positional[1..].join(","));
    let body = last_child_text(function);
    let body = body.trim();
    body == plain || body == format!("return{plain}")
}

/// The default of each parameter that has one, with its name.
fn written_defaults(function: &SyntaxNode) -> BTreeSet<(String, String)> {
    let parts = parameter_nodes(function);
    parts
        .windows(THREE_PARTS)
        .filter(|w| is_parameter(w[0]) && text(w[1]) == "=")
        .map(|w| (text(&w[0].children[0]), text(w[2])))
        .collect()
}

/// Whether a base class of the file has the method with other defaults, which the override changes.
fn changes_default(root: &SyntaxNode, ancestors: &[&SyntaxNode], function: &SyntaxNode) -> bool {
    let Some(class) = ancestors.iter().rev().find(|a| a.kind == "classdef") else {
        return false;
    };
    let bases: Vec<String> = class
        .children
        .iter()
        .filter(|c| c.kind != "block")
        .flat_map(leaves)
        .skip(2)
        .map(text)
        .collect();
    let name = defined_name(function);
    of_kinds(root, &["classdef"])
        .into_iter()
        .filter(|visit| defined_name(visit.node).is_some_and(|class| bases.contains(&class)))
        .flat_map(|visit| of_kinds(visit.node, &["funcdef"]))
        .any(|base| defined_name(base.node) == name && written_defaults(base.node) != written_defaults(function))
}

fn own_leaves<'t>(node: &'t SyntaxNode, top: bool, out: &mut Vec<&'t SyntaxNode>) {
    if !top && matches!(node.kind.as_str(), "funcdef" | "classdef" | "lambdef") {
        return;
    }
    if node.children.is_empty() {
        if node.fields.contains_key("text") {
            out.push(node);
        }
        return;
    }
    for child in &node.children {
        own_leaves(child, false, out);
    }
}

static IDENT: Pattern = Pattern::new(|| java_pattern("[A-Za-z_]\\w*"));

fn used_before_global(function: &SyntaxNode) -> Vec<Hit> {
    let mut globals: Vec<(String, usize)> = Vec::new();
    for visit in visits(function, &|k| k == "global_stmt") {
        if !nested_scope(&visit.ancestors) {
            for leaf in leaves(visit.node)
                .into_iter()
                .filter(|l| text(l) != "global")
            {
                globals.push((text(leaf), visit.node.span.start_line()));
            }
        }
    }
    if globals.is_empty() {
        return Vec::new();
    }
    let mut all = Vec::new();
    own_leaves(function, true, &mut all);
    all.into_iter()
        .filter(|leaf| {
            let word = text(leaf);
            globals
                .iter()
                .find(|(name, _)| *name == word)
                .is_some_and(|(_, line)| {
                    IDENT.is_whole_match(&word) && leaf.span.start_line() < *line
                })
        })
        .map(|leaf| Hit::at(leaf.span))
        .collect()
}

/// A method body that breaks the way `problem` names, or `None` when the problem is unknown.
pub fn method_body(problem: &str) -> Option<FindBoxed> {
    let problem = problem.to_owned();
    [
        "return-in-init",
        "useless-parent-delegation",
        "used-prior-global",
    ]
    .contains(&problem.as_str())
    .then(|| {
        Box::new(move |root: &SyntaxNode, _: &_| {
            let mut found = Vec::new();
            for visit in of_kinds(root, &["funcdef"]) {
                let function = visit.node;
                let in_class = visit.ancestors.iter().any(|a| a.kind == "classdef");
                match problem.as_str() {
                    "return-in-init" => {
                        if in_class
                            && defined_name(function).as_deref() == Some("__init__")
                            && returns_value(function)
                        {
                            found.push(Hit::at(function.span));
                        }
                    }
                    "useless-parent-delegation" => {
                        if in_class && delegates_only(function) && !changes_default(root, &visit.ancestors, function) {
                            found.push(Hit::at(function.span));
                        }
                    }
                    _ => found.extend(used_before_global(function)),
                }
            }
            found
        }) as FindBoxed
    })
}

// ---- class limits ----

static SELF_TARGET: Pattern = Pattern::new(|| java_pattern("^self\\.(\\w+)[:=](?!=)"));

fn instance_attributes(class: &SyntaxNode) -> usize {
    let names: BTreeSet<String> = visits(class, &|k| k == "expr_stmt")
        .into_iter()
        .filter(|v| !v.ancestors.iter().skip(1).any(|a| a.kind == "classdef"))
        .filter_map(|v| {
            SELF_TARGET
                .captures(&text(v.node))
                .map(|c| c.text(1).to_owned())
        })
        .collect();
    names.len()
}

fn ancestor_count(class: &SyntaxNode) -> usize {
    let source = text(class);
    let (Some(open), Some(colon)) = (source.find('('), source.find(':')) else {
        return 0;
    };
    let Some(close) = source[..colon].rfind(')') else {
        return 0;
    };
    if open > colon || close < open {
        return 0;
    }
    let inside = &source[open + 1..close];
    if inside.is_empty() {
        0
    } else {
        inside.split(',').count()
    }
}

fn public_methods(class: &SyntaxNode) -> usize {
    visits(class, &|k| k == "funcdef")
        .into_iter()
        .filter(|v| {
            !v.ancestors
                .iter()
                .skip(1)
                .any(|a| a.kind == "funcdef" || a.kind == "classdef")
                && !defined_name(v.node).unwrap_or_default().starts_with('_')
        })
        .count()
}

/// A class over a limit (`instance-attributes`, `ancestors`) or under one (`public-methods`);
/// the count is the `{value}` of the message. `None` when the problem is unknown.
pub fn class_limit(problem: &str, limit: usize) -> Option<FindBoxed> {
    let problem = problem.to_owned();
    ["instance-attributes", "ancestors", "public-methods"]
        .contains(&problem.as_str())
        .then(|| {
            Box::new(move |root: &SyntaxNode, _: &_| {
                of_kinds(root, &["classdef"])
                    .into_iter()
                    .filter_map(|visit| {
                        let class = visit.node;
                        let (count, violates) = match problem.as_str() {
                            "instance-attributes" => {
                                let c = instance_attributes(class);
                                (c, c > limit)
                            }
                            "ancestors" => {
                                let c = ancestor_count(class);
                                (c, c > limit)
                            }
                            _ => {
                                let c = public_methods(class);
                                let exempt = visit.ancestors.iter().any(|a| a.kind == "decorated")
                                    || has_bases(class)
                                    || defined_name(class).as_deref() == Some("Meta");
                                (c, !exempt && c < limit)
                            }
                        };
                        violates.then(|| Hit::with(class.span, count.to_string()))
                    })
                    .collect()
            }) as FindBoxed
        })
}
