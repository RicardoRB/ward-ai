//! Checks whose exception depends on what a name means where it is read, and on the order of its
//! bindings.
use super::bodies::own_scope;
use super::helpers::{defined_name, of_kinds};
use super::scope_names::{FileNames, Names, base_names};
use super::support::Hit;
use crate::domain::syntax::{plain_name, unwrap};
use std::sync::LazyLock;
use ward_analysis_api::domain::ir::{SourceUnit, SyntaxNode};
use ward_analysis_engine::domain::check::{leaves, Shape, text};
use ward_analysis_engine::domain::regex::JavaRegex;

fn shapes(written: &[&str]) -> Vec<Shape> {
    written.iter().filter_map(|shape| Shape::parse(shape).ok()).collect()
}

// ---- use-implicit-booleaness-not-len ----

/// A `len()` call that is the condition of an `if` or `while`, unless its argument is only ever a
/// generator, which has no truth test to use instead.
#[must_use]
pub fn len_as_condition(root: &SyntaxNode, _unit: &SourceUnit) -> Vec<Hit> {
    let file = FileNames::new(root);
    of_kinds(root, &["if_stmt", "while_stmt"])
        .into_iter()
        .filter(|visit| {
            measured(visit.node).is_some_and(|argument| {
                !plain_name(argument).is_some_and(|name| {
                    file.lookup(&visit.ancestors, &text(name)).is_some_and(|(_, names)| only_generators(&names))
                })
            })
        })
        .map(|visit| Hit::at(visit.node.span))
        .collect()
}

/// The argument of `len()` when the condition is that call or its negation.
fn measured(statement: &SyntaxNode) -> Option<&SyntaxNode> {
    let mut condition = unwrap(statement.children.get(1)?);
    if condition.kind == "not_test" {
        condition = unwrap(condition.children.get(1)?);
    }
    let [function, trailer] = condition.children.as_slice() else { return None };
    let [open, argument, _] = trailer.children.as_slice() else { return None };
    (text(function) == "len" && text(open) == "(").then(|| only_argument(argument))
}

/// The expression of an argument list that holds one argument.
fn only_argument(listed: &SyntaxNode) -> &SyntaxNode {
    match listed.children.as_slice() {
        [only] if matches!(listed.kind.as_str(), "arglist" | "argument") => only_argument(only),
        _ => listed,
    }
}

fn only_generators(names: &Names<'_>) -> bool {
    let bound = &names.bound;
    let defined = !(names.functions.is_empty() && names.classes.is_empty());
    bound.parameter.is_none() && !bound.other && bound.unpacked.is_empty() && !names.imported && !defined
        && !bound.values.is_empty()
        && bound.values.iter().all(|value| is_generator(value))
}

static GENERATOR: LazyLock<Vec<Shape>> =
    LazyLock::new(|| shapes(&["(atom '(' (testlist_comp _ comp_for) ')')"]));

fn is_generator(value: &SyntaxNode) -> bool {
    GENERATOR.iter().any(|shape| shape.matches(unwrap(value)))
}

// ---- unnecessary-lambda ----

static PASSES_ON: LazyLock<Vec<Shape>> = LazyLock::new(|| {
    shapes(&[
        "(lambdef 'lambda' $a@chain ':' (atom_expr $f@chain (trailer '(' $a@chain ')')))",
        "(lambdef 'lambda' $a@chain ':' (atom_expr $f@chain (trailer '.' $m@chain) (trailer '(' $a@chain ')')))",
        "(lambdef 'lambda' (varargslist $a@chain ',' $b@chain) ':' (atom_expr $f@chain (trailer '(' (arglist $a@chain ',' $b@chain) ')')))",
        "(lambdef 'lambda' (varargslist $a@chain ',' $b@chain) ':' (atom_expr $f@chain (trailer '.' $m@chain) (trailer '(' (arglist $a@chain ',' $b@chain) ')')))",
    ])
});

/// The lambdas that call a member of their own argument.
static ON_ARGUMENT: LazyLock<Vec<Shape>> = LazyLock::new(|| {
    shapes(&[
        "(lambdef 'lambda' $a@chain ':' (atom_expr $a@chain ..))",
        "(lambdef 'lambda' (varargslist $a@chain ',' $b@chain) ':' (atom_expr $a@chain ..))",
        "(lambdef 'lambda' (varargslist $a@chain ',' $b@chain) ':' (atom_expr $b@chain ..))",
    ])
});

/// A lambda that only passes its arguments on, unless the callable may be another object by the
/// time the lambda runs.
#[must_use]
pub fn unnecessary_lambda(root: &SyntaxNode, _unit: &SourceUnit) -> Vec<Hit> {
    let file = FileNames::new(root);
    of_kinds(root, &["lambdef"])
        .into_iter()
        .filter(|visit| {
            !ON_ARGUMENT.iter().any(|shape| shape.matches(visit.node))
                && callee(visit.node).is_some_and(|name| !read_late(&file, &visit.ancestors, visit.node, &name))
        })
        .map(|visit| Hit::at(visit.node.span))
        .collect()
}

/// The first name of the callable that the lambda passes its arguments to.
fn callee(lambda: &SyntaxNode) -> Option<String> {
    let captures = PASSES_ON.iter().find_map(|shape| shape.bindings(lambda))?;
    let (_, chain) = captures.into_iter().find(|(name, _)| name == "f")?;
    chain.split(|c: char| !c.is_alphanumeric() && c != '_').next().map(str::to_owned)
}

/// Whether the name is bound or deleted after the lambda is made, or again by a loop around it.
fn read_late<'t>(file: &FileNames<'t>, ancestors: &[&'t SyntaxNode], lambda: &SyntaxNode, name: &str) -> bool {
    if ancestors.iter().any(|around| loops_over(around, name)) {
        return true;
    }
    let Some((scope, _)) = file.lookup(ancestors, name) else {
        return false;
    };
    let bindings = file.sites(scope, name);
    let made = lambda.span.start_offset();
    let encloses = |node: &SyntaxNode| node.span.start_offset() <= made && made < node.span.end_offset();
    // a single definition of the module exists by the time the body of a function runs
    if scope.kind == "file_input" && in_a_body(ancestors, made) && matches!(*bindings, [one] if defines(one)) {
        return false;
    }
    let later = bindings.iter().any(|binding| {
        binding.span.end_offset() > made && !(matches!(binding.kind.as_str(), "funcdef" | "classdef") && encloses(binding))
    });
    later
        || ancestors.iter().filter(|a| matches!(a.kind.as_str(), "for_stmt" | "while_stmt")).any(|around| {
            let inside = around.span.start_offset()..around.span.end_offset();
            bindings.iter().any(|binding| inside.contains(&binding.span.start_offset()))
        })
}

/// Whether a comprehension around the lambda takes `name` for one element after the other.
fn loops_over(around: &SyntaxNode, name: &str) -> bool {
    let mut clauses: Vec<&SyntaxNode> = around.children.iter().filter(|child| is_clause(child)).collect();
    while let Some(clause) = clauses.pop() {
        // `for targets in values`
        let mut parts = clause.children.iter().skip_while(|part| text(part) != "for").skip(1);
        if parts.next().is_some_and(|targets| leaves(targets).iter().any(|leaf| text(leaf) == name)) {
            return true;
        }
        clauses.extend(clause.children.iter().filter(|child| is_clause(child)));
    }
    false
}

/// A `for` or an `if` of a comprehension, which hold the clauses that follow them.
fn is_clause(node: &SyntaxNode) -> bool {
    node.kind.ends_with("comp_for") || matches!(node.kind.as_str(), "comp_if" | "comp_iter")
}

fn in_a_body(ancestors: &[&SyntaxNode], at: usize) -> bool {
    ancestors
        .iter()
        .filter(|a| a.kind == "funcdef")
        .filter_map(|function| function.children.last())
        .any(|body| body.span.start_offset() <= at)
}

fn defines(binding: &SyntaxNode) -> bool {
    matches!(binding.kind.as_str(), "funcdef" | "classdef" | "import_name" | "import_from")
}

// ---- bad-builtin ----

/// A call of the builtin `map` or `filter`, not of a function of the file with that name.
#[must_use]
pub fn map_or_filter(root: &SyntaxNode, _unit: &SourceUnit) -> Vec<Hit> {
    let file = FileNames::new(root);
    of_kinds(root, &["atom_expr"])
        .into_iter()
        .filter(|visit| {
            let [function, trailer, ..] = visit.node.children.as_slice() else { return false };
            let name = text(function);
            matches!(name.as_str(), "map" | "filter")
                && trailer.children.first().is_some_and(|open| text(open) == "(")
                && !calls_own(&file, &visit.ancestors, visit.node, &name)
        })
        .map(|visit| Hit::at(visit.node.span))
        .collect()
}

/// Whether a function of the file is what the name means when the call runs: in a function, any
/// definition of it; at the top of the file, one that is written before.
fn calls_own<'t>(file: &FileNames<'t>, ancestors: &[&'t SyntaxNode], call: &SyntaxNode, name: &str) -> bool {
    let inside = ancestors.iter().any(|a| a.kind == "funcdef");
    file.lookup(ancestors, name).is_some_and(|(_, names)| {
        !names.bound.binds()
            && names.functions.iter().any(|own| inside || own.span.end_offset() <= call.span.start_offset())
    })
}

// ---- use-maxsplit-arg ----

const SPLIT_AT_END: &str = "(trailer '.' #split|rsplit) (trailer '(' STRING ')') (trailer '[' (| NUMBER/^0$/ (expr '-' NUMBER/^1$/)) ']'))";

/// The first shape captures the class of a call such as `Name(value).split(...)`, the second what
/// `split` is read from. A dictionary, list or tuple that holds the call is not the call.
static SPLITS: LazyLock<Vec<Shape>> = LazyLock::new(|| {
    shapes(&[
        &format!("(atom_expr $c:_ (trailer '(' ..) {SPLIT_AT_END}"),
        &format!("(atom_expr .. $c:_ {SPLIT_AT_END}"),
    ])
});

/// A split indexed at one end, unless a class of the file with its own `split` is what is split.
#[must_use]
pub fn split_at_one_end(root: &SyntaxNode, _unit: &SourceUnit) -> Vec<Hit> {
    let file = FileNames::new(root);
    of_kinds(root, &["atom_expr"])
        .into_iter()
        .filter(|visit| {
            SPLITS
                .iter()
                .find_map(|shape| shape.bindings(visit.node))
                .is_some_and(|captures| !captures.iter().any(|(_, name)| splits_itself(&file, &visit.ancestors, name)))
        })
        .map(|visit| Hit::at(visit.node.span))
        .collect()
}

fn splits_itself<'t>(file: &FileNames<'t>, ancestors: &[&'t SyntaxNode], name: &str) -> bool {
    file.class_named(ancestors, name)
        .is_some_and(|class| ["split", "rsplit"].iter().any(|method| !own_methods(class, method).is_empty()))
}

// ---- method-cache-max-size-none ----

const UNBOUNDED: &str = "(| #cache (atom_expr #cache (trailer '(' ')')) (atom_expr #functools (trailer '.' #cache)) (atom_expr #lru_cache (trailer '(' (| 'None' (argument #maxsize '=' 'None')) ')')) (atom_expr #functools (trailer '.' #lru_cache) (trailer '(' (| 'None' (argument #maxsize '=' 'None')) ')')))";

static CACHED: LazyLock<Vec<Shape>> = LazyLock::new(|| {
    shapes(&[&format!(
        "(decorated (| (decorator '@' {UNBOUNDED} NEWLINE) (decorators .. (decorator '@' {UNBOUNDED} NEWLINE) ..)) ..)"
    )])
});

/// An unbounded cache on a method, unless the class is an enum, whose members live as long as it.
#[must_use]
pub fn cache_on_method(root: &SyntaxNode, _unit: &SourceUnit) -> Vec<Hit> {
    let file = FileNames::new(root);
    of_kinds(root, &["decorated"])
        .into_iter()
        .filter(|visit| {
            // The shape first: it is cheap, and few definitions have it.
            // The nearest class decides: a class inside an enum is no enum.
            CACHED.iter().any(|shape| shape.matches(visit.node))
                && visit.ancestors.iter().rev().find(|a| a.kind == "classdef").is_some_and(|class| !is_enum(&file, class))
        })
        .map(|visit| Hit::at(visit.node.span))
        .collect()
}

static CACHED_HEAD: LazyLock<Option<JavaRegex>> =
    LazyLock::new(|| JavaRegex::new(r"^@(functools\.)?(lru_cache|cache)(?![\w.])").ok());

/// A method whose first decorator is a `functools` cache, unless its class is an enum.
#[must_use]
pub fn cached_instance_method(root: &SyntaxNode, _unit: &SourceUnit) -> Vec<Hit> {
    let Some(cache) = CACHED_HEAD.as_ref() else { return Vec::new() };
    let file = FileNames::new(root);
    of_kinds(root, &["decorated"])
        .into_iter()
        .filter(|visit| {
            let scopes = ["classdef", "funcdef", "async_funcdef", "lambdef"];
            let around = visit.ancestors.iter().rev().find(|a| scopes.contains(&a.kind.as_str()));
            cache.is_match(&text(visit.node))
                && around.is_some_and(|class| class.kind == "classdef" && !is_enum(&file, class))
        })
        .map(|visit| Hit::at(visit.node.span))
        .collect()
}

const ENUM_BASES: [&str; 6] = ["enum.Enum", "enum.IntEnum", "enum.StrEnum", "enum.Flag", "enum.IntFlag", "enum.ReprEnum"];

/// Whether the class, or a class of the file that it derives from, has an enum base: one that is
/// imported from `enum`, or one of its names that the file neither imports nor defines.
pub(super) fn is_enum<'t>(file: &FileNames<'t>, class: &'t SyntaxNode) -> bool {
    file.lineage(class).iter().any(|one| {
        let above = file.ancestors_of(one);
        base_names(one).iter().any(|base| {
            let meant = file.meanings(above, base);
            if !meant.is_empty() {
                return meant.iter().any(|one| ENUM_BASES.contains(&one.as_str()));
            }
            let last = base.rsplit('.').next().unwrap_or_default();
            let known = ENUM_BASES.iter().any(|one| one.strip_prefix("enum.") == Some(last));
            known && file.class_named(above, base).is_none()
        })
    })
}

/// The methods called `name` that the class body itself defines.
pub(super) fn own_methods<'t>(class: &'t SyntaxNode, name: &str) -> Vec<&'t SyntaxNode> {
    own_scope(class, &["funcdef"]).into_iter().filter(|f| defined_name(f).as_deref() == Some(name)).collect()
}

#[cfg(test)]
mod tests {
    use super::{CACHED, GENERATOR, ON_ARGUMENT, PASSES_ON, SPLITS};

    #[test]
    fn every_written_shape_is_read() {
        assert_eq!(PASSES_ON.len(), 4);
        assert_eq!(ON_ARGUMENT.len(), 3);
        assert_eq!(GENERATOR.len(), 1);
        assert_eq!(CACHED.len(), 1);
        assert_eq!(SPLITS.len(), 2);
    }
}
