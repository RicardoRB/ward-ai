//! Calls resolved through the imports of a file, and the statement shapes of the assert, boolean
//! argument, builtin shadowing and format rules.
use crate::domain::syntax::DUNDER_MARKERS_LEN;
use super::bodies::{assigned_names, parameter_names};
use super::helpers::{
    MethodSignature, bare_name, binding_targets, binding_value, module_definitions, of_kinds, unwrap_any,
};
use super::support::{FindBoxed, Hit, Pattern, java_pattern};
use crate::domain::flow::{Aliases, import_aliases};
use crate::domain::syntax::{identifier, is_identifier};
use std::collections::BTreeSet;
use ward_analysis_api::domain::ir::{SourceUnit, SyntaxNode};
use ward_analysis_engine::domain::check::{Visit, callback_names, leaves, text};

/// The children of `assert condition, message`: the keyword, the condition, the comma and the message.
const ASSERT_MESSAGE_PARTS: usize = 4;
/// The children that end an `else` clause: the keyword, the colon and the block.
const ELSE_CLAUSE_PARTS: usize = 3;

// ---- calls ----

/// What a call must be, and where it stands, to be reported.
#[derive(Debug, Clone, Default)]
pub struct CallSpec {
    /// The dotted names a callee resolves to; a bare name is a builtin the file does not define.
    pub callees: BTreeSet<String>,
    /// Report only a call with fewer positional arguments than this and none named `keyword`.
    pub positional_below: Option<usize>,
    /// The keyword argument that fills the same parameter as the missing positional one.
    pub keyword: Option<String>,
    /// The text the first positional argument must be.
    pub first_argument: Option<String>,
    /// An argument index and a text that the string literal at that index must not hold.
    pub lacks: Option<(usize, String)>,
    /// The methods that, called on the result right away, make the call fine.
    pub exempt_chain: Vec<String>,
    /// The call must stand in an `async def`.
    pub in_async: bool,
    /// The call must be a whole statement, its result unused.
    pub as_statement: bool,
    /// The call must stand in a class whose base list names this.
    pub in_class_base: Option<String>,
}

pub(super) struct Call {
    pub(super) awaited: bool,
    pub(super) path: Vec<String>,
    pub(super) arguments: Vec<Vec<String>>,
    pub(super) after: Vec<String>,
}

pub(super) fn tokens(node: &SyntaxNode) -> Vec<String> {
    leaves(node).into_iter().map(text).collect()
}

fn dotted_prefix(words: &[String]) -> Option<(Vec<String>, usize)> {
    let mut path = vec![words.first().filter(|w| is_identifier(w))?.clone()];
    let mut at = 1;
    while words.get(at).is_some_and(|w| w == ".") {
        path.push(words.get(at + 1).filter(|w| is_identifier(w))?.clone());
        at += 2;
    }
    words.get(at).is_some_and(|w| w == "(").then_some((path, at))
}

pub(super) fn split_arguments(words: &[String]) -> Option<(Vec<Vec<String>>, usize)> {
    let mut depth = 0_usize;
    let mut arguments = vec![Vec::new()];
    for (at, word) in words.iter().enumerate() {
        match word.as_str() {
            "(" | "[" | "{" => depth += 1,
            ")" | "]" | "}" => {
                depth = depth.checked_sub(1)?;
                if depth == 0 {
                    if arguments.last().is_some_and(Vec::is_empty) {
                        arguments.pop();
                    }
                    return Some((arguments, at));
                }
            }
            "," if depth == 1 => {
                arguments.push(Vec::new());
                continue;
            }
            _ => {}
        }
        if at > 0 {
            arguments.last_mut()?.push(word.clone());
        }
    }
    None
}

pub(super) fn parse_call(node: &SyntaxNode) -> Option<Call> {
    let all = tokens(node);
    let words = all.strip_prefix(&["await".to_owned()]).unwrap_or(&all);
    let (path, open) = dotted_prefix(words)?;
    let (arguments, close) = split_arguments(&words[open..])?;
    Some(Call {
        awaited: words.len() != all.len(),
        path,
        arguments,
        after: words[open + close + 1..].to_vec(),
    })
}

pub(super) fn is_keyword(argument: &[String]) -> bool {
    argument.len() > 2 && argument[1] == "=" && is_identifier(&argument[0])
}

pub(super) fn is_splat(argument: &[String]) -> bool {
    argument.first().is_some_and(|w| w == "*" || w == "**")
}

pub(super) fn resolve(path: &[String], aliases: &Aliases, defined: &BTreeSet<String>) -> Option<String> {
    let (head, rest) = path.split_first()?;
    match aliases.get(head) {
        Some(target) => Some(std::iter::once(target.as_str()).chain(rest.iter().map(String::as_str)).collect::<Vec<_>>().join(".")),
        None if rest.is_empty() => (!defined.contains(head)).then(|| head.clone()),
        None if head == "self" => Some(path.join(".")),
        None => None,
    }
}

/// Whether a function around the call binds the bare name the call uses, so it is not a builtin.
pub(super) fn rebound(visit: &Visit<'_>, path: &[String]) -> bool {
    let [name] = path else { return false };
    visit.ancestors.iter().filter(|a| a.kind == "funcdef").any(|function| {
        parameter_names(function).contains(name) || assigned_names(function).contains(name)
    })
}

fn nearest<'t>(visit: &Visit<'t>, kinds: &[&str]) -> Option<(usize, &'t SyntaxNode)> {
    visit
        .ancestors
        .iter()
        .enumerate()
        .rev()
        .find(|(_, a)| kinds.contains(&a.kind.as_str()))
        .map(|(at, a)| (at, *a))
}

fn in_async_function(visit: &Visit<'_>) -> bool {
    nearest(visit, &["funcdef", "lambdef"]).is_some_and(|(at, function)| {
        function.kind == "funcdef"
            && at > 0
            && matches!(visit.ancestors[at - 1].kind.as_str(), "async_stmt" | "async_funcdef")
    })
}

const WRAPPERS: [&str; 7] = ["testlist_star_expr", "test", "or_test", "and_test", "not_test", "comparison", "expr"];

fn is_statement(visit: &Visit<'_>) -> bool {
    let mut above = visit.ancestors.iter().rev();
    above
        .find(|a| !(WRAPPERS.contains(&a.kind.as_str()) && a.children.len() == 1))
        .is_some_and(|a| a.kind == "expr_stmt" && a.children.len() == 1)
}

fn in_class_with_base(visit: &Visit<'_>, base: &str) -> bool {
    nearest(visit, &["classdef"]).is_some_and(|(_, class)| {
        tokens(class)
            .into_iter()
            .skip(2)
            .take_while(|w| w != ":")
            .any(|w| w == base)
    })
}

fn string_literal(argument: &[String]) -> Option<&str> {
    let [only] = argument else { return None };
    let body = only.trim_start_matches(|c: char| c.is_ascii_alphabetic());
    (body.starts_with('"') || body.starts_with('\'')).then_some(body)
}

impl CallSpec {
    fn arguments_match(&self, call: &Call) -> bool {
        let positional = call.arguments.iter().filter(|a| !is_keyword(a)).collect::<Vec<_>>();
        if call.arguments.iter().any(|a| is_splat(a)) {
            return false;
        }
        if let Some(below) = self.positional_below {
            let named = self.keyword.as_ref().is_some_and(|k| call.arguments.iter().any(|a| is_keyword(a) && &a[0] == k));
            if positional.len() >= below || named {
                return false;
            }
        }
        if let Some(first) = &self.first_argument
            && positional.first().map(|a| a.concat()).as_deref() != Some(first.as_str())
        {
            return false;
        }
        match &self.lacks {
            Some((index, needle)) => positional
                .get(*index)
                .and_then(|a| string_literal(a))
                .is_some_and(|literal| !literal.contains(needle.as_str())),
            None => true,
        }
    }

    fn chain_exempt(&self, call: &Call) -> bool {
        call.after.len() > 1
            && call.after[0] == "."
            && self.exempt_chain.iter().any(|m| *m == call.after[1])
    }

    fn holds(&self, visit: &Visit<'_>, aliases: &Aliases, defined: &BTreeSet<String>) -> bool {
        let Some(call) = parse_call(visit.node) else { return false };
        resolve(&call.path, aliases, defined).is_some_and(|name| self.callees.contains(&name))
            && !rebound(visit, &call.path)
            && self.arguments_match(&call)
            && !self.chain_exempt(&call)
            && (!self.in_async || in_async_function(visit))
            && (!self.as_statement || (!call.awaited && is_statement(visit)))
            && self.in_class_base.as_ref().is_none_or(|base| in_class_with_base(visit, base))
    }
}

/// Each call that meets the `spec`.
pub fn call_to(spec: CallSpec) -> FindBoxed {
    Box::new(move |root, unit| {
        let aliases = import_aliases(root, Some(unit.path()));
        let defined = module_definitions(root).into_keys().collect();
        of_kinds(root, &["atom_expr"])
            .into_iter()
            .filter(|visit| spec.holds(visit, &aliases, &defined))
            .map(|visit| Hit::at(visit.node.span))
            .collect()
    })
}

// ---- asserts ----

fn asserts(root: &SyntaxNode) -> Vec<Visit<'_>> {
    of_kinds(root, &["assert_stmt"])
}

fn assert_test(statement: &SyntaxNode) -> Option<&SyntaxNode> {
    statement.children.get(1)
}

/// An assert whose message is a `print(...)` call, which prints and leaves the message `None`.
#[must_use]
pub fn assert_print_message(root: &SyntaxNode, _unit: &SourceUnit) -> Vec<Hit> {
    asserts(root)
        .into_iter()
        .filter(|v| {
            v.node.children.len() == ASSERT_MESSAGE_PARTS
                && tokens(&v.node.children[3]).starts_with(&["print".to_owned(), "(".to_owned()])
        })
        .map(|v| Hit::at(v.node.span))
        .collect()
}

/// An assert whose condition joins several checks with `and`.
#[must_use]
pub fn composite_assertion(root: &SyntaxNode, _unit: &SourceUnit) -> Vec<Hit> {
    asserts(root)
        .into_iter()
        .filter(|v| assert_test(v.node).is_some_and(|t| unwrap_any(t).kind == "and_test"))
        .map(|v| Hit::at(v.node.span))
        .collect()
}

/// An assert whose condition is a literal that is always false.
#[must_use]
pub fn assert_always_false(root: &SyntaxNode, _unit: &SourceUnit) -> Vec<Hit> {
    asserts(root)
        .into_iter()
        .filter(|v| {
            assert_test(v.node).is_some_and(|t| {
                matches!(text(unwrap_any(t)).as_str(), "False" | "0" | "None" | "\"\"" | "''")
            })
        })
        .map(|v| Hit::at(v.node.span))
        .collect()
}

/// A walrus assignment inside an assert, which `python -O` removes together with the assert.
#[must_use]
pub fn assignment_in_assert(root: &SyntaxNode, _unit: &SourceUnit) -> Vec<Hit> {
    of_kinds(root, &["namedexpr_test"])
        .into_iter()
        .filter(|v| v.node.children.iter().any(|c| c.children.is_empty() && text(c) == ":="))
        .filter(|v| {
            v.ancestors
                .iter()
                .rev()
                .take_while(|a| !matches!(a.kind.as_str(), "funcdef" | "classdef" | "lambdef"))
                .any(|a| a.kind == "assert_stmt")
        })
        .map(|v| Hit::at(v.node.span))
        .collect()
}

// ---- statements and expressions ----

/// An `else:` whose block holds only an `if`, which `elif` writes with one less level.
#[must_use]
pub fn collapsible_else_if(root: &SyntaxNode, _unit: &SourceUnit) -> Vec<Hit> {
    of_kinds(root, &["if_stmt"])
        .into_iter()
        .filter_map(|v| {
            let parts = &v.node.children;
            let last = parts.last().filter(|b| b.kind == "block")?;
            let keyword = parts.get(parts.len().checked_sub(ELSE_CLAUSE_PARTS)?)?;
            (keyword.children.is_empty() && text(keyword) == "else").then_some(())?;
            let inner = super::shapes::sole_if(last)?;
            Some(Hit::at(inner.span))
        })
        .collect()
}

fn enclosing_class_name(visit: &Visit<'_>) -> Option<String> {
    let (_, class) = nearest(visit, &["classdef"])?;
    class.children.iter().find(|c| c.kind == "name").map(identifier)
}

fn first_parameter(visit: &Visit<'_>) -> Option<String> {
    let (_, function) = nearest(visit, &["funcdef"])?;
    MethodSignature::of(function)?.positional_names().first().map(|n| (*n).to_owned())
}

/// `super(Class, self)` inside `Class`, which `super()` writes without repeating either name.
#[must_use]
pub fn super_with_parameters(root: &SyntaxNode, _unit: &SourceUnit) -> Vec<Hit> {
    of_kinds(root, &["atom_expr"])
        .into_iter()
        .filter(|v| {
            let words = tokens(v.node);
            let [s, open, class, comma, first, close, ..] = words.as_slice() else { return false };
            s == "super"
                && open == "("
                && comma == ","
                && close == ")"
                && enclosing_class_name(v).is_some_and(|name| name == *class)
                && first_parameter(v).is_some_and(|name| name == *first)
        })
        .map(|v| Hit::at(v.node.span))
        .collect()
}

static PERCENT_SPEC: Pattern = Pattern::new(|| {
    java_pattern("%(?:\\([^)]*\\))?[#0\\-+]*(?:\\d+|\\*)?(?:\\.(?:\\d+|\\*))?[diouxXeEfFgGcrsa]")
});

fn binary_parts<'t>(node: &'t SyntaxNode, operator: &str) -> Option<(&'t SyntaxNode, &'t SyntaxNode)> {
    let [left, op, right] = node.children.as_slice() else { return None };
    (op.children.is_empty() && text(op) == operator).then_some((left, right))
}

/// A string literal formatted with `%`, which an f-string or `str.format` writes more clearly.
#[must_use]
pub fn printf_string_formatting(root: &SyntaxNode, _unit: &SourceUnit) -> Vec<Hit> {
    of_kinds(root, &["expr"])
        .into_iter()
        .filter(|v| {
            binary_parts(v.node, "%").is_some_and(|(left, _)| {
                let literal = unwrap_any(left);
                let source = text(literal);
                literal.kind == "STRING"
                    && source.starts_with(['"', '\'', 'r', 'u', 'R', 'U'])
                    && PERCENT_SPEC.is_match(&source)
            })
        })
        .map(|v| Hit::at(v.node.span))
        .collect()
}

fn is_list_literal(node: &SyntaxNode) -> bool {
    let atom = unwrap_any(node);
    atom.kind == "atom" && atom.children.first().is_some_and(|c| c.children.is_empty() && text(c) == "[")
        && atom.children.last().is_some_and(|c| text(c) == "]")
        && !holds_comprehension(atom)
}

fn is_list_comprehension(node: &SyntaxNode) -> bool {
    let atom = unwrap_any(node);
    atom.kind == "atom" && holds_comprehension(atom)
}

/// Whether a comprehension clause sits directly in this list, not inside one of its elements.
fn holds_comprehension(atom: &SyntaxNode) -> bool {
    atom.children.iter().any(|c| {
        c.kind == "comp_iter" || c.kind.contains("comp_for") || (c.kind.contains("comp") && holds_comprehension(c))
    })
}

/// A list literal added to another sequence, which `[*other, ...]` builds in one step.
#[must_use]
pub fn collection_literal_concatenation(root: &SyntaxNode, _unit: &SourceUnit) -> Vec<Hit> {
    of_kinds(root, &["expr"])
        .into_iter()
        .filter(|v| {
            binary_parts(v.node, "+").is_some_and(|(left, right)| {
                (is_list_literal(left) || is_list_literal(right)) && !is_number_or_string(left) && !is_number_or_string(right)
                    && !is_list_comprehension(left) && !is_list_comprehension(right)
            })
        })
        .map(|v| Hit::at(v.node.span))
        .collect()
}

fn is_number_or_string(node: &SyntaxNode) -> bool {
    matches!(unwrap_any(node).kind.as_str(), "NUMBER" | "STRING")
}

// ---- boolean arguments ----

const BOOLEAN_FRIENDLY: &[&str] = &[
    "add", "append", "count", "discard", "extend", "get", "getattr", "hasattr", "index", "insert",
    "pop", "remove", "set", "setattr", "setdefault", "update", "bool", "int", "str", "float",
    "isinstance", "super", "write", "print", "setitem",
];

/// A call that passes `True` or `False` as a positional argument, which hides what it switches.
#[must_use]
pub fn boolean_positional_value_in_call(root: &SyntaxNode, _unit: &SourceUnit) -> Vec<Hit> {
    of_kinds(root, &["atom_expr"])
        .into_iter()
        .filter(|v| {
            let Some(call) = parse_call(v.node) else { return false };
            let method = call.path.last().map_or("", String::as_str);
            !BOOLEAN_FRIENDLY.contains(&method)
                && !method.starts_with("__")
                && call.arguments.iter().any(|a| matches!(a.as_slice(), [only] if only == "True" || only == "False"))
        })
        .map(|v| Hit::at(v.node.span))
        .collect()
}

fn positional_parameters(function: &SyntaxNode) -> Vec<&SyntaxNode> {
    let Some(list) = function
        .children
        .iter()
        .find(|c| c.kind == "parameters")
        .and_then(|p| p.children.iter().find(|c| c.kind == "typedargslist"))
    else {
        return Vec::new();
    };
    let mut found = Vec::new();
    for part in &list.children {
        if part.children.is_empty() && matches!(text(part).as_str(), "*" | "**") {
            break;
        }
        if part.kind == "tfpdef" {
            found.push(part);
        }
    }
    found
}

fn has_default(function: &SyntaxNode, parameter: &SyntaxNode) -> Option<String> {
    let list = function.children.iter().find(|c| c.kind == "parameters")?.children.iter().find(|c| c.kind == "typedargslist")?;
    let at = list.children.iter().position(|c| std::ptr::eq(c, parameter))?;
    let equals = list.children.get(at + 1)?;
    (equals.children.is_empty() && text(equals) == "=").then_some(())?;
    Some(text(list.children.get(at + 2)?))
}

fn boolean_parameters(
    root: &SyntaxNode,
    wanted: impl Fn(&SyntaxNode, &SyntaxNode) -> bool,
) -> Vec<Hit> {
    // A function handed to a call as an argument is a callback: its caller fixes the positional signature.
    let callbacks = callback_names(root);
    of_kinds(root, &["funcdef"])
        .into_iter()
        .filter(|v| {
            let name = v.node.children.iter().find(|c| c.kind == "name").map(identifier).unwrap_or_default();
            !callbacks.contains(&name)
                && !(name.starts_with("__") && name.ends_with("__")) && !super::helpers::property_accessor(&v.ancestors) && !super::helpers::decorated_with(&v.ancestors, "override")
        })
        .flat_map(|v| {
            positional_parameters(v.node)
                .into_iter()
                .filter(|p| wanted(v.node, p))
                .map(|p| Hit::at(p.span))
                .collect::<Vec<_>>()
        })
        .collect()
}

/// A positional parameter whose default is `True` or `False`.
#[must_use]
pub fn boolean_default_value_positional_argument(root: &SyntaxNode, _unit: &SourceUnit) -> Vec<Hit> {
    boolean_parameters(root, |function, parameter| {
        has_default(function, parameter).is_some_and(|d| d == "True" || d == "False")
    })
}

/// A positional parameter annotated `bool`.
#[must_use]
pub fn boolean_type_hint_positional_argument(root: &SyntaxNode, _unit: &SourceUnit) -> Vec<Hit> {
    boolean_parameters(root, |_, parameter| {
        let [_, colon, annotation, ..] = parameter.children.as_slice() else { return false };
        colon.children.is_empty() && text(colon) == ":" && text(annotation) == "bool"
    })
}

// ---- names ----

const BUILTINS: &[&str] = &[
    "abs", "all", "any", "ascii", "bin", "bool", "breakpoint", "bytearray", "bytes", "callable",
    "chr", "classmethod", "compile", "complex", "delattr", "dict", "dir", "divmod", "enumerate",
    "eval", "exec", "filter", "float", "format", "frozenset", "getattr", "globals", "hasattr",
    "hash", "help", "hex", "id", "input", "int", "isinstance", "issubclass", "iter", "len", "list",
    "locals", "map", "max", "memoryview", "min", "next", "object", "oct", "open", "ord", "pow",
    "print", "property", "range", "repr", "reversed", "round", "set", "setattr", "slice", "sorted",
    "staticmethod", "str", "sum", "super", "tuple", "type", "vars", "zip", "aiter", "anext",
];

/// A variable assigned a name that a builtin already has.
#[must_use]
pub fn builtin_variable_shadowing(root: &SyntaxNode, _unit: &SourceUnit) -> Vec<Hit> {
    of_kinds(root, &["expr_stmt"])
        .into_iter()
        // A class attribute is not a variable of the surrounding scope: it shadows nothing inside the methods.
        .filter(|v| !nearest(v, &["funcdef", "classdef"]).is_some_and(|(_, a)| a.kind == "classdef"))
        .flat_map(|v| {
            binding_targets(v.node)
                .into_iter()
                .filter(|t| bare_name(t).is_some_and(|n| BUILTINS.contains(&n.as_str())))
                .map(|t| Hit::at(t.span))
                .collect::<Vec<_>>()
        })
        .collect()
}

static CLASS_FACTORY: Pattern = Pattern::new(|| {
    java_pattern("^(?:\\w+\\.)*(?:namedtuple|NamedTuple|TypedDict|make_dataclass|new_class|type|TypeVar|NewType|ParamSpec|TypeVarTuple)\\(")
});

/// The names a function declares `global` or `nonlocal`, which its assignments bind elsewhere.
fn declared_outside(function: &SyntaxNode) -> BTreeSet<String> {
    super::bodies::own_scope(function, &["global_stmt", "nonlocal_stmt"])
        .into_iter()
        .flat_map(|declaration| declaration.children.iter().filter(|c| c.kind == "name").map(text))
        .collect()
}

/// A name assigned directly in a function body that `pattern` does not accept. Attribute and item
/// targets bind no name, a name declared `global` or `nonlocal` is not a local, an attribute of a
/// class defined inside the function is not a local, and a class built by a factory call keeps
/// the style of a class.
pub fn local_variable_name(pattern: ward_analysis_engine::domain::regex::JavaRegex) -> FindBoxed {
    Box::new(move |root: &SyntaxNode, _unit: &SourceUnit| {
        of_kinds(root, &["expr_stmt"])
            .into_iter()
            .filter(|v| nearest(v, &["funcdef", "classdef", "lambdef"]).is_some_and(|(_, a)| a.kind == "funcdef"))
            .filter(|v| !CLASS_FACTORY.is_match(&text(binding_value(v.node))))
            .flat_map(|v| {
                let outside = nearest(&v, &["funcdef"]).map(|(_, f)| declared_outside(f)).unwrap_or_default();
                binding_targets(v.node)
                    .into_iter()
                    .filter_map(|target| {
                        bare_name(target)
                            .filter(|name| !outside.contains(name) && !pattern.is_whole_match(name))
                            .map(|name| Hit::with(target.span, name))
                    })
                    .collect::<Vec<_>>()
            })
            .collect()
    })
}

/// A function parameter named like a builtin.
#[must_use]
pub fn builtin_argument_shadowing(root: &SyntaxNode, _unit: &SourceUnit) -> Vec<Hit> {
    of_kinds(root, &["parameters"])
        .into_iter()
        .flat_map(|v| of_kinds(v.node, &["tfpdef"]))
        .filter(|p| {
            p.node.children.first().is_some_and(|n| BUILTINS.contains(&identifier(n).as_str()))
        })
        .map(|p| Hit::at(p.node.span))
        .collect()
}

const DUNDERS: &[&str] = &[
    "__abs__", "__add__", "__aenter__", "__aexit__", "__aiter__", "__and__", "__anext__",
    "__await__", "__bool__", "__bytes__", "__call__", "__ceil__", "__class_getitem__", "__complex__",
    "__contains__", "__copy__", "__deepcopy__", "__del__", "__delattr__", "__delete__",
    "__delitem__", "__dir__", "__divmod__", "__enter__", "__eq__", "__exit__", "__float__",
    "__floor__", "__floordiv__", "__format__", "__fspath__", "__ge__", "__get__", "__getattr__",
    "__getattribute__", "__getitem__", "__getnewargs__", "__getnewargs_ex__", "__getstate__",
    "__gt__", "__hash__", "__iadd__", "__iand__", "__ifloordiv__", "__ilshift__", "__imatmul__",
    "__imod__", "__imul__", "__index__", "__init__", "__init_subclass__", "__instancecheck__",
    "__int__", "__invert__", "__ior__", "__ipow__", "__irshift__", "__isub__", "__iter__",
    "__itruediv__", "__ixor__", "__le__", "__len__", "__length_hint__", "__lshift__", "__lt__",
    "__matmul__", "__missing__", "__mod__", "__mul__", "__ne__", "__neg__", "__new__", "__next__",
    "__or__", "__pos__", "__post_init__", "__pow__", "__prepare__", "__radd__", "__rand__",
    "__rdivmod__", "__reduce__", "__reduce_ex__", "__repr__", "__reversed__", "__rfloordiv__",
    "__rlshift__", "__rmatmul__", "__rmod__", "__rmul__", "__ror__", "__round__", "__rpow__",
    "__rrshift__", "__rshift__", "__rsub__", "__rtruediv__",
];
const MORE_DUNDERS: &[&str] = &[
    "__rxor__", "__set__", "__set_name__", "__setattr__", "__setitem__", "__setstate__",
    "__sizeof__", "__str__", "__sub__", "__subclasscheck__", "__subclasses__", "__truediv__",
    "__trunc__", "__xor__", "__buffer__", "__release_buffer__", "__replace__", "__mro_entries__",
    "__subclasshook__", "__html__", "__html_format__", "__array__", "__array_ufunc__", "__array_wrap__",
    "__array_function__", "__array_interface__", "__array_struct__",
];

/// A method with a double-underscore name that Python does not define.
#[must_use]
pub fn bad_dunder_method_name(root: &SyntaxNode, _unit: &SourceUnit) -> Vec<Hit> {
    of_kinds(root, &["funcdef"])
        .into_iter()
        .filter_map(|v| {
            let name = identifier(v.node.children.iter().find(|c| c.kind == "name")?);
            let in_class = nearest(&v, &["funcdef", "classdef"]).is_some_and(|(_, a)| a.kind == "classdef");
            let dunder = name.len() > DUNDER_MARKERS_LEN && name.starts_with("__") && name.ends_with("__");
            (in_class && dunder && !DUNDERS.contains(&name.as_str()) && !MORE_DUNDERS.contains(&name.as_str()))
                .then(|| Hit::at(v.node.span))
        })
        .collect()
}

/// An `__eq__` or `__ne__` whose other operand is annotated `Any`, where `object` is the type.
#[must_use]
pub fn any_eq_ne_annotation(root: &SyntaxNode, _unit: &SourceUnit) -> Vec<Hit> {
    of_kinds(root, &["funcdef"])
        .into_iter()
        .filter(|v| {
            let name = v.node.children.iter().find(|c| c.kind == "name").map(identifier).unwrap_or_default();
            let in_class = nearest(v, &["funcdef", "classdef"]).is_some_and(|(_, a)| a.kind == "classdef");
            in_class
                && (name == "__eq__" || name == "__ne__")
                && positional_parameters(v.node).get(1).is_some_and(|p| {
                    let [_, colon, annotation, ..] = p.children.as_slice() else { return false };
                    text(colon) == ":" && matches!(text(annotation).as_str(), "Any" | "typing.Any")
                })
        })
        .map(|v| Hit::at(v.node.span))
        .collect()
}
