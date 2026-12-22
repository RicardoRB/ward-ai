//! Calls of this module's functions, and methods against the classes they override.
use super::bodies::child;
use super::class_index::class_assignments;
use super::helpers::{Param, decorator_names_near, of_kinds, split_list, values_of};
use crate::domain::summary::origins::Origins;
use super::shapes::class_name_of;
use super::support::{FindBoxed, Hit, Pattern, java_pattern};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::text;

static KEYWORD: Pattern = Pattern::new(|| java_pattern("^(\\w+)=(?!=)(?s:(.*))$"));
static FUNCTION_NAME: Pattern = Pattern::new(|| java_pattern("^def\\s*(\\w+)"));
static INIT_CALL: Pattern = Pattern::new(|| java_pattern("^(\\w+)\\.__init__\\(self"));
// `self.name = ...`, with `self` a whole word: `cls_self.name = ...` assigns an attribute of
// another object.
static SELF_ASSIGN: Pattern = Pattern::new(|| java_pattern("(?<![\\w.])self\\.(\\w+)=(?!=)"));
// Decorators whose result takes or replaces an assigned value, so `self.name = ...` hides nothing.
const WRITABLE_DESCRIPTORS: [&str; 4] = [
    "functools.cached_property",
    "django.utils.functional.cached_property",
    "cached_property.cached_property",
    "sqlalchemy.ext.hybrid.hybrid_property",
];
static BASES: Pattern =
    Pattern::new(|| java_pattern("^(?:async\\s*)?class\\s*\\w+\\s*\\(([^)]*)\\)"));

struct Signature {
    positional: Vec<Param>,
    keyword_only: Vec<Param>,
    positional_only: Vec<String>,
    has_kwargs: bool,
}

fn param(item: &str) -> Param {
    let name: String = item
        .chars()
        .take_while(|c| c.is_alphanumeric() || *c == '_')
        .collect();
    Param {
        name,
        has_default: item.contains('='),
    }
}

fn signature(parameters: &str) -> Signature {
    let inside = parameters.trim();
    let inner = if inside.len() >= 2 {
        &inside[1..inside.len() - 1]
    } else {
        ""
    };
    let mut found = Signature {
        positional: Vec::new(),
        keyword_only: Vec::new(),
        positional_only: Vec::new(),
        has_kwargs: false,
    };
    let mut after_star = false;
    for item in split_list(inner) {
        if item == "/" {
            found
                .positional_only
                .extend(found.positional.iter().map(|p| p.name.clone()));
        } else if item.starts_with("**") {
            found.has_kwargs = true;
        } else if item.starts_with('*') {
            after_star = true;
        } else if after_star {
            found.keyword_only.push(param(&item));
        } else {
            found.positional.push(param(&item));
        }
    }
    found
}

fn function_name(function: &SyntaxNode) -> String {
    function
        .children
        .windows(2)
        .find(|pair| text(&pair[0]) == "def")
        .map(|pair| text(&pair[1]))
        .unwrap_or_default()
}

fn parameters_text(function: &SyntaxNode) -> String {
    text(child(function, "parameters").unwrap_or(function))
}

// Decorators of a library that return the function with the signature it had.
const KEEPS_SIGNATURE: [&str; 12] = [
    "functools.lru_cache",
    "functools.cache",
    "functools.singledispatch",
    "contextlib.contextmanager",
    "contextlib.asynccontextmanager",
    "typing.overload",
    "typing.final",
    "typing.override",
    "typing_extensions.override",
    "abc.abstractmethod",
    "atexit.register",
    "pytest.fixture",
];
const PYTEST_MARKS: &str = "pytest.mark.";
// A decorator of an object that a library built (`@app.command()` of a click group or a Typer app)
// makes a command out of the function.
const COMMAND_FORMS: [&str; 2] = ["command", "group"];

/// Whether a decorator written as `written` replaces the function with a callable that has other
/// parameters (`click.command` reads them from the command line, `mock.patch` adds an argument),
/// given the names `commands` that earlier functions made commands.
fn replaces_signature(written: &str, origins: &Origins, commands: &BTreeSet<String>) -> bool {
    let (root, form) = written.split_once('.').map_or((written, ""), |(root, rest)| {
        (root, rest.rsplit('.').next().unwrap_or(rest))
    });
    if origins.is_imported(root) {
        let resolved = origins.resolve(written);
        return !KEEPS_SIGNATURE.contains(&resolved.as_str()) && !resolved.starts_with(PYTEST_MARKS);
    }
    (origins.is_built(root) || commands.contains(root)) && COMMAND_FORMS.contains(&form)
}

fn top_level_functions(root: &SyntaxNode) -> HashMap<String, Signature> {
    let origins = Origins::of(root);
    let mut commands = BTreeSet::new();
    let mut found = HashMap::new();
    for visit in of_kinds(root, &["funcdef"]).into_iter().filter(|v| {
        !v.ancestors
            .iter()
            .any(|a| a.kind == "funcdef" || a.kind == "classdef")
    }) {
        let name = function_name(visit.node);
        let replaced = decorator_names_near(&visit.ancestors)
            .iter()
            .any(|written| replaces_signature(written, &origins, &commands));
        if replaced {
            commands.insert(name);
        } else {
            found.insert(name, signature(&parameters_text(visit.node)));
        }
    }
    found
}

/// Whether a function declared directly in the body of `scope` has this name.
fn defines_function(scope: &SyntaxNode, name: &str) -> bool {
    super::bodies::own_scope(scope, &["funcdef"])
        .into_iter()
        .any(|nested| function_name(nested) == name)
}

fn shadowed(ancestors: &[&SyntaxNode], name: &str) -> bool {
    let functions: Vec<&SyntaxNode> = ancestors
        .iter()
        .copied()
        .filter(|a| a.kind == "funcdef")
        .collect();
    functions.iter().any(|f| !values_of(f, name).is_empty())
        || functions.iter().any(|f| defines_function(f, name))
        || functions.iter().any(|f| {
            let sig = signature(&parameters_text(f));
            sig.positional
                .iter()
                .chain(&sig.keyword_only)
                .any(|p| p.name == name)
        })
}

fn violates(problem: &str, sig: &Signature, arguments: &[String]) -> bool {
    let (mut keywords, mut positional) = (Vec::new(), 0);
    for argument in arguments {
        if argument.starts_with('*') {
            return false;
        }
        match KEYWORD.captures(argument) {
            Some(named) if named.range(0).is_some_and(|r| r.1 == argument.len()) => {
                keywords.push(named.text(1).to_owned());
            }
            _ => positional += 1,
        }
    }
    match problem {
        "no-value-for-parameter" => sig
            .positional
            .iter()
            .skip(positional)
            .any(|p| !p.has_default && !keywords.contains(&p.name)),
        "missing-kwoa" => sig
            .keyword_only
            .iter()
            .any(|p| !p.has_default && !keywords.contains(&p.name)),
        "kwarg-superseded" => sig
            .positional
            .iter()
            .take(positional)
            .any(|p| keywords.contains(&p.name)),
        _ => !sig.has_kwargs && sig.positional_only.iter().any(|n| keywords.contains(n)),
    }
}

/// The name and the written arguments of `name(...)`, read from the syntax tree so a quote or a
/// bracket inside a string argument never changes the count; `None` for any other expression.
fn plain_call(call: &SyntaxNode) -> Option<(String, Vec<String>)> {
    let [callee, trailer] = call.children.as_slice() else {
        return None;
    };
    let parts = trailer.children.as_slice();
    if callee.kind != "atom" || callee.children.len() != 1 || callee.children[0].kind != "name" || trailer.kind != "trailer" || parts.first().map(text).as_deref() != Some("(") {
        return None;
    }
    let inside: Vec<&SyntaxNode> = parts[1..parts.len().saturating_sub(1)].iter().collect();
    let arguments: Vec<&SyntaxNode> = match inside.as_slice() {
        [list] if list.kind == "arglist" => list.children.iter().filter(|part| text(part) != ",").collect(),
        other => other.to_vec(),
    };
    Some((text(callee), arguments.into_iter().map(text).collect()))
}

/// A call of a module-level function that breaks the way `problem` names, or `None` when the
/// problem is unknown.
pub fn same_module_call(problem: &str) -> Option<FindBoxed> {
    let problem = problem.to_owned();
    [
        "no-value-for-parameter",
        "missing-kwoa",
        "kwarg-superseded",
        "positional-only",
    ]
    .contains(&problem.as_str())
    .then(|| {
        Box::new(move |root: &SyntaxNode, _: &_| {
            let functions = top_level_functions(root);
            let mut found = Vec::new();
            for visit in of_kinds(root, &["atom_expr"]) {
                let Some((name, arguments)) = plain_call(visit.node) else {
                    continue;
                };
                let Some(sig) = functions.get(&name) else {
                    continue;
                };
                if !shadowed(&visit.ancestors, &name) && violates(&problem, sig, &arguments) {
                    found.push(Hit::at(visit.node.span));
                }
            }
            found
        }) as FindBoxed
    })
}

struct Members {
    methods: BTreeMap<String, bool>,
    finals: BTreeSet<String>,
    attributes: BTreeSet<String>,
}

fn owner(ancestors: &[&SyntaxNode]) -> String {
    for ancestor in ancestors.iter().rev() {
        match ancestor.kind.as_str() {
            "classdef" => return class_name_of(&text(ancestor)),
            "funcdef" => return String::new(),
            _ => {}
        }
    }
    String::new()
}

fn decorated_starting(ancestors: &[&SyntaxNode], prefix: &str) -> bool {
    ancestors
        .last()
        .is_some_and(|a| a.kind == "decorated" && text(a).starts_with(prefix))
}

fn first(pattern: &Pattern, source: &str) -> String {
    pattern
        .captures(source)
        .map(|c| c.text(1).to_owned())
        .unwrap_or_default()
}

fn members(root: &SyntaxNode, name: &str) -> Members {
    let mut found = Members {
        methods: BTreeMap::new(),
        finals: BTreeSet::new(),
        attributes: class_assignments(root, name),
    };
    for visit in of_kinds(root, &["funcdef"]) {
        if owner(&visit.ancestors) == name {
            let method = first(&FUNCTION_NAME, &text(visit.node));
            found.methods.insert(
                method.clone(),
                decorated_starting(&visit.ancestors, "@property"),
            );
            if decorated_starting(&visit.ancestors, "@final") {
                found.finals.insert(method);
            }
        }
    }
    for visit in of_kinds(root, &["classdef"]) {
        let source = text(visit.node);
        if class_name_of(&source) == name {
            found.attributes.extend(
                SELF_ASSIGN
                    .captures_all(&source)
                    .iter()
                    .map(|c| c.text(1).to_owned()),
            );
        }
    }
    found
}

fn bases(class_text: &str) -> Vec<String> {
    BASES.captures(class_text).map_or_else(Vec::new, |header| {
        header
            .text(1)
            .split(',')
            .filter(|b| !b.contains('=') && !b.trim().is_empty())
            .map(|b| b.trim().to_owned())
            .collect()
    })
}

struct Model {
    bases: HashMap<String, Vec<String>>,
    members: HashMap<String, Members>,
    // Names that two classes of the file share: the members read by name belong to both, so no
    // method of such a class can be told to be hidden by an attribute of its own class.
    shared_names: BTreeSet<String>,
}

fn model(root: &SyntaxNode) -> Model {
    let mut found = Model {
        bases: HashMap::new(),
        members: HashMap::new(),
        shared_names: BTreeSet::new(),
    };
    for visit in of_kinds(root, &["classdef"]) {
        let source = text(visit.node);
        let name = class_name_of(&source);
        if found.members.contains_key(&name) {
            found.shared_names.insert(name.clone());
        }
        found.bases.insert(name.clone(), bases(&source));
        found.members.insert(name.clone(), members(root, &name));
    }
    found
}

fn overrides(root: &SyntaxNode, model: &Model) -> Vec<Hit> {
    let mut found = Vec::new();
    for visit in of_kinds(root, &["funcdef"]) {
        let class = owner(&visit.ancestors);
        let name = first(&FUNCTION_NAME, &text(visit.node));
        if class.is_empty() || name.is_empty() {
            continue;
        }
        let property = decorated_starting(&visit.ancestors, "@property");
        for base in model.bases.get(&class).into_iter().flatten() {
            let clash = model
                .members
                .get(base)
                .and_then(|parent| parent.methods.get(&name))
                .is_some_and(|parent_property| *parent_property != property);
            if clash {
                found.push(Hit::at(visit.node.span));
            }
        }
    }
    found
}

/// Whether the function is wrapped in a descriptor, not left as a method of the class.
fn descriptor(ancestors: &[&SyntaxNode], origins: &Origins) -> bool {
    super::helpers::property_accessor(ancestors)
        || super::batch12::declared_attr(ancestors, origins)
        || decorator_names_near(ancestors)
            .iter()
            .any(|name| WRITABLE_DESCRIPTORS.contains(&origins.resolve(name).as_str()))
}

fn hidden(root: &SyntaxNode, model: &Model) -> Vec<Hit> {
    let origins = Origins::of(root);
    of_kinds(root, &["funcdef"])
        .into_iter()
        .filter(|visit| {
            let name = first(&FUNCTION_NAME, &text(visit.node));
            let class = owner(&visit.ancestors);
            !model.shared_names.contains(&class)
                && model
                    .members
                    .get(&class)
                    .is_some_and(|own| own.attributes.contains(&name))
                    && !descriptor(&visit.ancestors, &origins)
        })
        .map(|visit| Hit::at(visit.node.span))
        .collect()
}

fn parent_init(root: &SyntaxNode, model: &Model) -> Vec<Hit> {
    of_kinds(root, &["atom_expr"])
        .into_iter()
        .filter(|visit| {
            let source = text(visit.node);
            let class = super::class_index::enclosing_class(&visit.ancestors);
            INIT_CALL.captures(&source).is_some_and(|call| {
                let target = call.text(1);
                !class.is_empty()
                    && target != "object"
                    && !model
                        .bases
                        .get(&class)
                        .is_some_and(|b| b.iter().any(|x| x == target))
            })
        })
        .map(|visit| Hit::at(visit.node.span))
        .collect()
}

fn finals(root: &SyntaxNode, model: &Model) -> Vec<Hit> {
    let mut found = Vec::new();
    for visit in of_kinds(root, &["funcdef"]) {
        let name = first(&FUNCTION_NAME, &text(visit.node));
        for base in model
            .bases
            .get(&owner(&visit.ancestors))
            .into_iter()
            .flatten()
        {
            if model
                .members
                .get(base)
                .is_some_and(|p| p.finals.contains(&name))
            {
                found.push(Hit::at(visit.node.span));
            }
        }
    }
    found
}

/// A method that clashes with its class's bases the way `problem` names, or `None` when the
/// problem is unknown.
pub fn class_override(problem: &str) -> Option<FindBoxed> {
    let problem = problem.to_owned();
    [
        "invalid-overridden-method",
        "method-hidden",
        "non-parent-init-called",
        "overridden-final-method",
    ]
    .contains(&problem.as_str())
    .then(|| {
        Box::new(move |root: &SyntaxNode, _: &_| {
            let model = model(root);
            match problem.as_str() {
                "invalid-overridden-method" => overrides(root, &model),
                "method-hidden" => hidden(root, &model),
                "non-parent-init-called" => parent_init(root, &model),
                _ => finals(root, &model),
            }
        }) as FindBoxed
    })
}
