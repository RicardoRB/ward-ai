//! Checks whose exception is decided name by name or default by default: an overriding method
//! keeps the name of the base, an immutable default is safe to share, an enum member outlives
//! its cache.
use super::bodies::own_scope;
use super::django_settings::shapes;
use super::helpers::{decorator_names, decorator_names_near, of_kinds, unwrap_any};
use super::scope_names::{FileNames, base_names};
use super::support::{FindBoxed, Hit};
use crate::domain::syntax::words;
use std::cell::OnceCell;
use std::sync::LazyLock;
use std::collections::BTreeSet;
use ward_analysis_api::domain::ir::{SourceUnit, SyntaxNode};
use ward_analysis_engine::domain::check::{Shape, first_descendant, text};
use ward_analysis_engine::domain::regex::JavaRegex;

/// The parts of `parameter = value`.
const PARAMETER_WITH_DEFAULT: usize = 3;

/// The children of `: annotation = value`.
const ANNOTATED_WITH_VALUE: usize = 4;

/// Built-in types whose values cannot change.
const IMMUTABLE_BUILTINS: [&str; 7] = ["int", "float", "complex", "bool", "str", "bytes", "frozenset"];
/// Types of `typing` and `pathlib` whose values cannot change, given arguments that cannot.
const IMMUTABLE_IMPORTS: [&str; 7] = [
    "typing.Tuple",
    "typing.FrozenSet",
    "typing.Optional",
    "typing.Union",
    "typing_extensions.Optional",
    "pathlib.Path",
    "pathlib.PurePath",
];
/// Modules every call of which gives another value each time.
const RANDOM_MODULES: [&str; 2] = ["random", "secrets"];
/// Calls that give another value at another time, in another process or in another directory.
const CHANGING_CALLS: [&str; 38] = [
    "time.time",
    "time.time_ns",
    "time.monotonic",
    "time.monotonic_ns",
    "time.perf_counter",
    "time.perf_counter_ns",
    "time.process_time",
    "time.process_time_ns",
    "time.thread_time",
    "time.thread_time_ns",
    "datetime.datetime.now",
    "datetime.datetime.utcnow",
    "datetime.datetime.today",
    "datetime.date.today",
    "uuid.uuid1",
    "uuid.uuid4",
    "uuid.uuid6",
    "uuid.uuid7",
    "uuid.uuid8",
    "os.getcwd",
    "os.getcwdb",
    "os.getpid",
    "os.getppid",
    "os.urandom",
    "os.getenv",
    "os.environ.get",
    "os.listdir",
    "os.path.abspath",
    "os.path.realpath",
    "os.path.expanduser",
    "pathlib.Path.cwd",
    "pathlib.Path.home",
    "tempfile.mkdtemp",
    "tempfile.mkstemp",
    "socket.gethostname",
    "getpass.getuser",
    "time.clock_gettime",
    "time.clock_gettime_ns",
];
/// Calls of `time` that read the clock when no time is given.
const CLOCK_WHEN_OMITTED: [&str; 4] = ["time.localtime", "time.gmtime", "time.ctime", "time.asctime"];
/// Methods of a path that read the current or the home directory, or follow links.
const PATH_LOOKUPS: [&str; 3] = [".resolve", ".absolute", ".expanduser"];

const OVERRIDE: [&str; 2] = ["typing.override", "typing_extensions.override"];
const OVERLOAD: [&str; 2] = ["typing.overload", "typing_extensions.overload"];

/// Whether a decorator of the function with these ancestors is one of `wanted`, imported.
fn decorated_as<'t>(file: &FileNames<'t>, ancestors: &[&'t SyntaxNode], wanted: &[&str]) -> bool {
    decorator_names_near(ancestors).iter().any(|written| file.means(ancestors, written, wanted))
}

/// Whether the function whose ancestors these are overrides a method of a base class: it says so
/// with `@override`, and its class has a base.
pub(super) fn overrides<'t>(file: &FileNames<'t>, ancestors: &[&'t SyntaxNode]) -> bool {
    let class = ancestors.iter().rev().find(|a| a.kind == "classdef");
    class.is_some_and(|class| base_names(class).iter().any(|base| base != "object"))
        && decorated_as(file, ancestors, &OVERRIDE)
}

/// Whether the nearest function above a parameter passes `fixed`, which is given the nodes above
/// the function.
fn owner_is<'t>(ancestors: &[&'t SyntaxNode], fixed: impl Fn(&[&'t SyntaxNode]) -> bool) -> bool {
    ancestors.iter().rposition(|node| node.kind == "funcdef").is_some_and(|at| fixed(&ancestors[..at]))
}

/// A function name outside `pattern`, unless an `@override` method takes it from its base.
pub fn function_name(pattern: JavaRegex) -> FindBoxed {
    Box::new(move |root, _| {
        let file = FileNames::new(root);
        of_kinds(root, &["funcdef"])
            .into_iter()
            .filter(|function| !overrides(&file, &function.ancestors))
            .filter_map(|function| first_descendant(function.node, "NAME", &BTreeSet::new()))
            .filter_map(|name| misnamed(name, &pattern))
            .collect()
    })
}

/// A parameter name outside `pattern`, unless an `@override` method takes it from its base.
pub fn parameter_name(pattern: JavaRegex) -> FindBoxed {
    Box::new(move |root, _| {
        let file = FileNames::new(root);
        of_kinds(root, &["tfpdef"])
            .into_iter()
            .filter(|parameter| !owner_is(&parameter.ancestors, |above| overrides(&file, above)))
            .filter_map(|parameter| {
                first_descendant(parameter.node, "NAME|'_'|'type'|'match'|'case'", &BTreeSet::new())
            })
            .filter_map(|name| misnamed(name, &pattern))
            .collect()
    })
}

/// The name of a class, function or parameter outside `pattern`, unless an `@override` method
/// takes it from its base.
pub fn declared_name(pattern: JavaRegex) -> FindBoxed {
    Box::new(move |root, _| {
        let file = FileNames::new(root);
        of_kinds(root, &["classdef", "funcdef", "tfpdef"])
            .into_iter()
            .filter(|declared| declared.node.kind != "funcdef" || !overrides(&file, &declared.ancestors))
            .filter_map(|declared| first_descendant(declared.node, "NAME", &BTreeSet::new()))
            .filter_map(|name| misnamed(name, &pattern))
            .collect()
    })
}

/// A public function without a docstring; an `@override` method is documented where it is first
/// declared.
#[must_use]
pub fn missing_method_docstring(root: &SyntaxNode, _unit: &SourceUnit) -> Vec<Hit> {
    let file = FileNames::new(root);
    of_kinds(root, &["funcdef"])
        .into_iter()
        .filter(|function| {
            let name = function.node.children.get(1).map(text).unwrap_or_default();
            !name.starts_with('_') && !DOCUMENTED.iter().any(|shape| shape.matches(function.node)) && !overrides(&file, &function.ancestors)
        })
        .map(|function| Hit::at(function.node.span))
        .collect()
}

/// The functions whose body starts with a string.
static DOCUMENTED: LazyLock<Vec<Shape>> = LazyLock::new(|| {
    shapes(&[
        "(funcdef .. (block NEWLINE INDENT (simple_stmts (expr_stmt STRING) ..) ..))",
        "(funcdef .. (block (simple_stmts (expr_stmt STRING) ..)))",
    ])
});

fn misnamed(name: &SyntaxNode, pattern: &JavaRegex) -> Option<Hit> {
    let written = text(name);
    (!pattern.is_whole_match(&written)).then(|| Hit::with(name.span, written))
}

/// A parameter named like one of `builtins`; the signature of an `@override` or `@overload`
/// function is not its own.
#[must_use]
pub(super) fn builtin_parameters(root: &SyntaxNode, builtins: &[&str]) -> Vec<Hit> {
    let file = FileNames::new(root);
    of_kinds(root, &["tfpdef"])
        .into_iter()
        .filter(|parameter| parameter.ancestors.iter().any(|a| a.kind == "parameters"))
        .filter(|parameter| {
            parameter.node.children.first().is_some_and(|n| builtins.contains(&text(n).as_str()))
                && !owner_is(&parameter.ancestors, |above| overrides(&file, above) || decorated_as(&file, above, &OVERLOAD))
        })
        .map(|parameter| Hit::at(parameter.node.span))
        .collect()
}

/// What the file says about the values a default can safely share.
struct Shared<'t> {
    file: FileNames<'t>,
    /// The classes of the file that are frozen dataclasses.
    frozen: OnceCell<Vec<&'t SyntaxNode>>,
}

impl<'t> Shared<'t> {
    fn new(root: &'t SyntaxNode) -> Self {
        Self { file: FileNames::new(root), frozen: OnceCell::new() }
    }

    /// Whether every value of the annotated type is immutable.
    fn immutable(&self, annotation: &SyntaxNode, ancestors: &[&'t SyntaxNode]) -> bool {
        let source: String = text(annotation).split_whitespace().collect();
        self.immutable_type(source.trim_matches(['"', '\'']), ancestors)
    }

    /// `A | B`, each a type that cannot change.
    fn immutable_type(&self, written: &str, ancestors: &[&'t SyntaxNode]) -> bool {
        listed(written, '|').into_iter().all(|member| self.immutable_member(member, ancestors))
    }

    fn immutable_member(&self, member: &str, ancestors: &[&'t SyntaxNode]) -> bool {
        let (head, arguments) = member.split_once('[').map_or((member, None), |(head, rest)| (head, rest.strip_suffix(']')));
        if matches!(head, "None" | "...") {
            return true;
        }
        let arguments_hold = || {
            arguments.is_none_or(|inside| listed(inside, ',').into_iter().all(|one| self.immutable_type(one, ancestors)))
        };
        // `tuple` without arguments can hold anything
        if head == "tuple" {
            return arguments.is_some() && self.file.lookup(ancestors, head).is_none() && arguments_hold();
        }
        if IMMUTABLE_BUILTINS.contains(&head) {
            return self.file.lookup(ancestors, head).is_none() && arguments_hold();
        }
        let meant = self.file.meanings(ancestors, head);
        !meant.is_empty() && meant.iter().all(|name| IMMUTABLE_IMPORTS.contains(&name.as_str())) && arguments_hold()
    }

    /// Whether the value makes, itself or in its arguments, a call whose answer changes.
    fn changing(&self, value: &'t SyntaxNode, ancestors: &[&'t SyntaxNode]) -> bool {
        let inside = of_kinds(value, &["atom_expr"]).into_iter().map(|visit| visit.node);
        std::iter::once(value).chain(inside).any(|call| self.changing_call(call, ancestors))
    }

    fn changing_call(&self, call: &'t SyntaxNode, ancestors: &[&'t SyntaxNode]) -> bool {
        let parts: Vec<String> = call.children.iter().map(text).collect();
        let Some(at) = parts.iter().position(|part| part.starts_with('(')) else { return false };
        let meant = self.file.meanings(ancestors, &parts[..at].concat());
        let looks_up = parts.windows(2).enumerate().any(|(at, pair)| {
            PATH_LOOKUPS.contains(&pair[0].as_str())
                && pair[1].starts_with('(')
                && !call.children[..at].iter().any(|part| self.built_from_file(part, ancestors))
        });
        looks_up || meant.iter().any(|name| is_changing(name, &parts[at]))
    }

    /// Whether the expression is built from `__file__`: it names it, or a name whose only
    /// assignment does.
    fn built_from_file(&self, part: &'t SyntaxNode, ancestors: &[&'t SyntaxNode]) -> bool {
        words(part).iter().any(|word| {
            word == "__file__"
                || self.file.lookup(ancestors, word).is_some_and(|(_, names)| {
                    matches!(names.bound.values[..], [value] if words(value).iter().any(|one| one == "__file__"))
                })
        })
    }

    /// Whether the call of `name` makes a frozen dataclass of the file, or a `NewType` of an
    /// immutable built-in type.
    fn immutable_instance(&self, value: &SyntaxNode, ancestors: &[&'t SyntaxNode]) -> bool {
        called_name(value).is_some_and(|name| {
            fixed_arguments(value) && (self.frozen_dataclass(&name, ancestors) || self.new_type(&name, ancestors))
        })
    }

    fn frozen_dataclass(&self, name: &str, ancestors: &[&'t SyntaxNode]) -> bool {
        let Some((_, names)) = self.file.lookup(ancestors, name) else { return false };
        let [class] = names.classes.as_slice() else { return false };
        let frozen = self.frozen.get_or_init(|| frozen_classes(&self.file));
        !names.bound.binds() && frozen.iter().any(|one| std::ptr::eq(*one, *class))
    }

    /// `name = NewType("name", base)` as the only binding of the name, over an immutable base.
    fn new_type(&self, name: &str, ancestors: &[&'t SyntaxNode]) -> bool {
        let Some((scope, _)) = self.file.lookup(ancestors, name) else { return false };
        let [statement] = self.file.sites(scope, name)[..] else { return false };
        let written: String = text(statement).split_whitespace().collect();
        let Some((_, value)) = written.split_once('=') else { return false };
        let Some((callee, arguments)) = value.split_once('(') else { return false };
        self.file.means(ancestors, callee, &["typing.NewType", "typing_extensions.NewType"])
            && arguments
                .strip_suffix(')')
                .and_then(|a| a.split(',').nth(1))
                .is_some_and(|base| self.immutable_type(base, ancestors))
    }
}

/// Whether the call of `name` with the arguments as written gives a changing answer.
fn is_changing(name: &str, arguments: &str) -> bool {
    let inside = arguments.strip_prefix('(').and_then(|rest| rest.strip_suffix(')')).unwrap_or_default();
    let given = listed(inside.trim(), ',').len();
    name.split('.').next().is_some_and(|module| RANDOM_MODULES.contains(&module))
        || CHANGING_CALLS.contains(&name)
        || CLOCK_WHEN_OMITTED.contains(&name) && given == 0
        || name == "time.strftime" && given < 2
}

fn frozen_classes<'t>(file: &FileNames<'t>) -> Vec<&'t SyntaxNode> {
    of_kinds(file.root, &["decorated"])
        .into_iter()
        .filter(|decorated| {
            own_scope(decorated.node, &["decorator"])
                .into_iter()
                .any(|decorator| is_frozen_dataclass(file, &decorated.ancestors, decorator))
        })
        .flat_map(|decorated| decorated.node.children.iter().filter(|c| c.kind == "classdef"))
        .collect()
}

/// `@dataclass(frozen=True)`: the argument of the dataclass decorator, not of another.
fn is_frozen_dataclass<'t>(file: &FileNames<'t>, ancestors: &[&'t SyntaxNode], decorator: &SyntaxNode) -> bool {
    let written: String = text(decorator).split_whitespace().collect();
    let Some((name, arguments)) = written.trim_start_matches('@').split_once('(') else { return false };
    file.means(ancestors, name, &["dataclasses.dataclass"]) && arguments.split([',', ')']).any(|one| one == "frozen=True")
}

/// Whether every argument of the call is a literal or the name of a constant.
fn fixed_arguments(value: &SyntaxNode) -> bool {
    let [_, trailer] = unwrap_any(value).children.as_slice() else { return false };
    let [_, listed, _] = trailer.children.as_slice() else { return trailer.children.len() == 2 };
    let arguments = if listed.kind == "arglist" { listed.children.iter().collect() } else { vec![listed] };
    arguments.into_iter().filter(|argument| text(argument) != ",").all(|argument| {
        match argument.children.as_slice() {
            [_, equals, value] if text(equals) == "=" => is_fixed(value),
            _ => is_fixed(argument),
        }
    })
}

/// A number, a string, `True`, `False`, `None`, a tuple of these, or a name written as a constant.
fn is_fixed(value: &SyntaxNode) -> bool {
    let written: String = text(value).split_whitespace().collect();
    let inside = written.strip_prefix('(').and_then(|rest| rest.strip_suffix(')'));
    match inside {
        Some(listed_values) => listed(listed_values, ',').into_iter().all(is_literal_text),
        None => is_literal_text(&written) || is_constant_name(&written),
    }
}

fn is_literal_text(written: &str) -> bool {
    let number = written.strip_prefix('-').unwrap_or(written);
    let quoted = written.trim_start_matches(['r', 'b', 'u', 'R', 'B', 'U']);
    matches!(written, "True" | "False" | "None")
        || number.starts_with(|c: char| c.is_ascii_digit()) && number.chars().all(|c| c.is_alphanumeric() || "._".contains(c))
        || ['"', '\''].iter().any(|quote| quoted.len() > 1 && quoted.starts_with(*quote) && quoted.ends_with(*quote))
}

/// `NAME` or `Owner.NAME`.
fn is_constant_name(written: &str) -> bool {
    let last = written.rsplit('.').next().unwrap_or_default();
    written.chars().all(|c| c.is_alphanumeric() || c == '_' || c == '.')
        && last.chars().any(char::is_uppercase)
        && !last.chars().any(char::is_lowercase)
}

/// The parts of `written` between the separators that stand in no bracket.
fn listed(written: &str, separator: char) -> Vec<&str> {
    let mut depth = 0_i32;
    written
        .split(|c| {
            depth += match c {
                '[' | '(' => 1,
                ']' | ')' => -1,
                _ => 0,
            };
            depth == 0 && c == separator
        })
        .filter(|part| !part.is_empty())
        .collect()
}

/// The plain name that the call `value` calls, when the callee is one name.
fn called_name(value: &SyntaxNode) -> Option<String> {
    let [head, trailer] = unwrap_any(value).children.as_slice() else { return None };
    text(trailer).starts_with('(').then(|| text(head))
}

/// Whether `value` is a call, or a call of a method, other than of `tuple` and `frozenset`.
fn is_default_call(value: &SyntaxNode) -> bool {
    let value = unwrap_any(value);
    value.kind == "atom_expr"
        && value.children.iter().skip(1).find(|c| !text(c).starts_with('.')).is_some_and(|c| text(c).starts_with('('))
}

impl<'t> Shared<'t> {
    /// Whether the call that is the default of `parameter` gives a value that the calls of the
    /// function should not share.
    fn shares(&self, parameter: &SyntaxNode, value: &'t SyntaxNode, ancestors: &[&'t SyntaxNode]) -> bool {
        if self.immutable_instance(value, ancestors) {
            return false;
        }
        let tuple_of = unwrap_any(value).children.first().is_some_and(|head| matches!(text(head).as_str(), "tuple" | "frozenset"));
        let fixed = tuple_of || parameter.children.get(2).is_some_and(|a| self.immutable(a, ancestors));
        !fixed || self.changing(unwrap_any(value), ancestors)
    }
}

/// A parameter list with a default that is a call whose result the calls of the function share
/// and can change.
#[must_use]
pub fn call_in_default(root: &SyntaxNode, _unit: &SourceUnit) -> Vec<Hit> {
    let shared = Shared::new(root);
    of_kinds(root, &["parameters"])
        .into_iter()
        .filter(|parameters| {
            let Some(list) = parameters.node.children.iter().find(|c| c.kind == "typedargslist") else {
                return false;
            };
            list.children.windows(PARAMETER_WITH_DEFAULT).any(|part| {
                let [parameter, assign, value] = part else { return false };
                text(assign) == "=" && is_default_call(value) && shared.shares(parameter, value, &parameters.ancestors)
            })
        })
        .map(|parameters| Hit::at(parameters.node.span))
        .collect()
}

/// Callees of a field default that give a value no instance can change.
const SHARED_CALLS: [&str; 11] =
    ["field", "tuple", "frozenset", "int", "float", "str", "bytes", "bool", "complex", "Decimal", "Fraction"];

/// A dataclass with a field whose default is a call that every instance shares.
#[must_use]
pub fn call_in_dataclass_default(root: &SyntaxNode, _unit: &SourceUnit) -> Vec<Hit> {
    let shared = Shared::new(root);
    of_kinds(root, &["decorated"])
        .into_iter()
        .filter(|decorated| is_dataclass(decorated.node))
        .filter(|decorated| {
            fields(decorated.node).into_iter().any(|value| {
                is_shared_call(value)
                    && !(fixed_arguments(value)
                        && called_name(value).is_some_and(|n| shared.new_type(&n, &decorated.ancestors)))
            })
        })
        .map(|decorated| Hit::at(decorated.node.span))
        .collect()
}

fn is_dataclass(decorated: &SyntaxNode) -> bool {
    decorator_names(decorated)
        .iter()
        .any(|name| name == "dataclass" || name == "dataclasses.dataclass")
}

/// The values of the annotated assignments of the class body.
fn fields(decorated: &SyntaxNode) -> Vec<&SyntaxNode> {
    decorated
        .children
        .iter()
        .filter(|child| child.kind == "classdef")
        .flat_map(|class| class.children.iter().filter(|c| c.kind == "block"))
        .flat_map(|block| own_scope(block, &["annassign"]))
        .filter(|assign| assign.children.len() == ANNOTATED_WITH_VALUE)
        .filter_map(|assign| assign.children.last())
        .collect()
}

/// `name(...)` or `module.name(...)` of a callee outside [`SHARED_CALLS`] and `Path`.
fn is_shared_call(value: &SyntaxNode) -> bool {
    let value = unwrap_any(value);
    let [head, trailer] = value.children.as_slice() else { return false };
    let head = text(head);
    value.kind == "atom_expr"
        && text(trailer).starts_with('(')
        && !SHARED_CALLS.contains(&head.as_str())
        && !matches!(head.as_str(), "Path" | "PurePath")
}
