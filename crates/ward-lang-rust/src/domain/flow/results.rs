//! Where each half of a `Result`, its success value and its error value, comes from: through the
//! adapters of `std::result::Result`, the variables it is kept in and the checks of those (#1372).

use super::accesses::contains;
use super::values::marker;
use crate::domain::trees::{child, find, is_token, text};
use std::collections::{HashMap, HashSet};
use ward_analysis_api::domain::ir::{
    ERROR_VALUE, FlowSite, RESULT_TAKEN, RESULT_VALUE, SUCCESS_VALUE, Span, SyntaxNode,
};

/// What a method does with the halves of its receiver, as its documentation says.
#[derive(Clone, Copy)]
enum Adapter {
    /// Both halves are those of the receiver.
    Same,
    /// The argument makes this half anew from the old one.
    Maps(&'static str),
    /// The argument takes this half and gives a result, whose halves join the other one.
    Chains(&'static str),
    /// An `Option` whose value is this half.
    Keeps(&'static str),
    /// A result whose error value is the argument.
    Fails,
}

const ADAPTERS: [(&str, Adapter); 15] = [
    ("map", Adapter::Maps(SUCCESS_VALUE)),
    ("map_err", Adapter::Maps(ERROR_VALUE)),
    ("and_then", Adapter::Chains(SUCCESS_VALUE)),
    ("or_else", Adapter::Chains(ERROR_VALUE)),
    ("inspect", Adapter::Same),
    ("inspect_err", Adapter::Same),
    ("as_ref", Adapter::Same),
    ("as_mut", Adapter::Same),
    ("as_deref", Adapter::Same),
    ("copied", Adapter::Same),
    ("cloned", Adapter::Same),
    ("ok", Adapter::Keeps(SUCCESS_VALUE)),
    ("err", Adapter::Keeps(ERROR_VALUE)),
    ("ok_or", Adapter::Fails),
    ("ok_or_else", Adapter::Fails),
];

/// The modules and types whose errors are the operating system's: they do not hold the path or the
/// data the call was given.
const SYSTEM_CALLS: [&str; 6] = ["fs::", "std::fs::", "tokio::fs::", "File::", "std::fs::File::", "OpenOptions::"];
/// The macros and jumps that leave the code around them.
const LEAVES: [&str; 7] = ["return", "break", "continue", "panic!", "unreachable!", "bail!", "std::process::exit"];
/// The names a constant may be written with, next to those of types and constants.
const CONSTANT_NAMES: [&str; 4] = ["from", "to_owned", "to_string", "into"];

/// A receiver, a dot, a method and its opening parenthesis at least.
const METHOD_CALL_PARTS: usize = 4;
/// A target, `=` and a value.
const ASSIGNMENT_PARTS: usize = 3;

/// An expression one half of a result comes from.
pub(super) struct Source<'a> {
    pub(super) node: &'a SyntaxNode,
    /// The half of the expression's own value that it gives.
    pub(super) half: &'static str,
    /// Whether the expression's value is part of the half; otherwise only how its calls are taken.
    pub(super) value: bool,
}

/// The variables of one body: what is written to each and where a check vouched for one.
#[derive(Default)]
pub(super) struct Variables {
    /// The values written to each variable all of whose writes are known.
    writes: HashMap<String, (Vec<SyntaxNode>, Span)>,
    /// Every variable and parameter.
    declared: HashSet<String>,
    /// The variables, the offsets between which a check holds them to a constant.
    vouched: Vec<(String, usize, usize)>,
}

impl Variables {
    pub(super) fn of(params: Option<&SyntaxNode>, body: &SyntaxNode) -> Self {
        let mut declared = HashMap::new();
        params.into_iter().chain([body]).for_each(|node| declarations(node, &mut declared));
        let mut written = HashMap::new();
        collect_writes(body, &mut written);
        let fixed = |name: &String| declared.get(name).is_none_or(|(count, mutable)| *count == 1 && !mutable);
        let ends: HashMap<String, usize> = written
            .iter()
            .filter_map(|(name, writes)| {
                let values = &writes.as_ref()?.0;
                Some((name.clone(), values.iter().map(|value| value.span.end_offset()).max()?))
            })
            .collect();
        let writes = written
            .into_iter()
            .filter(|(name, _)| declared.get(name).is_some_and(|(count, _)| *count == 1) && !lent(body, name))
            .filter_map(|(name, writes)| {
                let writes = writes?;
                let known = |value| mentioned(value).iter().all(&fixed) && !reads_outer(value, &ends);
                writes.0.iter().all(known).then_some((name, writes))
            })
            .collect();
        let mut vouched = Vec::new();
        collect_checks(body, &mut vouched);
        vouched.retain(|(name, ..)| fixed(name));
        Self { writes, declared: declared.into_keys().collect(), vouched }
    }

    /// Whether all the writes of the variable `name` are known.
    pub(super) fn knows(&self, name: &str) -> bool {
        self.writes.contains_key(name)
    }

    /// Where the `let` starts that a variable has `value` written to it from.
    pub(super) fn kept_from(&self, value: Span) -> Option<Span> {
        let writes = self.writes.values();
        writes.filter(|(values, _)| values.iter().any(|v| contains(v.span, value))).map(|(_, start)| *start).next()
    }

    /// Whether a check holds `subject` to a constant at `at`.
    pub(super) fn vouched(&self, subject: &SyntaxNode, at: Span) -> bool {
        let name = text(unwrapped(subject));
        self.vouched.iter().any(|(vouched, from, to)| *vouched == name && (*from..*to).contains(&at.start_offset()))
    }

    /// The expressions that the `half` of `value` comes from; `value` itself when it cannot be
    /// taken apart.
    pub(super) fn sources<'a>(&'a self, value: &'a SyntaxNode, half: &'static str) -> Vec<Source<'a>> {
        let mut found = Vec::new();
        self.collect(value, half, &mut found);
        found
    }

    fn collect<'a>(&'a self, value: &'a SyntaxNode, half: &'static str, found: &mut Vec<Source<'a>>) {
        let inner = unwrapped(value);
        if let Some((method, receiver, argument)) = method_call(inner)
            && let Some((_, adapter)) = ADAPTERS.iter().find(|(name, _)| *name == method)
        {
            return self.adapted(*adapter, &Adapted { call: inner, receiver, argument }, half, found);
        }
        if half == ERROR_VALUE && self.hides_error(inner) {
            return;
        }
        match self.writes.get(&text(inner)) {
            // the error value of a write that is not a call is not known
            Some((writes, _)) => writes
                .iter()
                .filter(|write| half == SUCCESS_VALUE || is_call(write))
                .for_each(|write| self.collect(write, half, found)),
            None => found.push(Source { node: inner, half, value: true }),
        }
    }

    /// Whether the error of the call `value` cannot be told from the call: that of a closure kept in
    /// a variable is not known, and that of a file operation holds nothing of its input.
    fn hides_error(&self, value: &SyntaxNode) -> bool {
        let called = value.children.first().filter(|_| value.children.get(1).is_some_and(|c| is_token(c, "'('")));
        called.map(text).is_some_and(|callee| {
            self.declared.contains(&callee) || SYSTEM_CALLS.iter().any(|path| callee.starts_with(path))
        })
    }
}

/// Taking the halves through the adapters of `Result`.
impl Variables {
    /// Each half of a receiver that the closure of an adapter in `node` drops, as the other half
    /// being all that passes: the sources of that other half.
    pub(super) fn passed_over<'a>(&'a self, node: &'a SyntaxNode) -> Vec<Source<'a>> {
        let Some((method, receiver, Some(argument))) = method_call(node) else {
            return Vec::new();
        };
        let dropped = match ADAPTERS.iter().find(|(name, _)| *name == method) {
            Some((_, Adapter::Maps(half) | Adapter::Chains(half))) => *half,
            _ => return Vec::new(),
        };
        if !closure(argument).is_some_and(|(reads, _)| !reads) {
            return Vec::new();
        }
        let kept = if dropped == SUCCESS_VALUE { ERROR_VALUE } else { SUCCESS_VALUE };
        let mut found = vec![Source { node: receiver, half: kept, value: false }];
        self.collect(receiver, kept, &mut found);
        found
    }

    fn adapted<'a>(&'a self, adapter: Adapter, on: &Adapted<'a>, half: &'static str, found: &mut Vec<Source<'a>>) {
        match adapter {
            Adapter::Maps(mapped) if mapped == half => self.applied(on, mapped, None, half, found),
            Adapter::Same | Adapter::Maps(_) => self.collect(on.receiver, half, found),
            Adapter::Chains(chained) => {
                if chained != half {
                    self.collect(on.receiver, half, found);
                }
                self.applied(on, chained, Some(half), half, found);
            }
            Adapter::Keeps(kept) if half == SUCCESS_VALUE => self.collect(on.receiver, kept, found),
            Adapter::Keeps(_) => {}
            Adapter::Fails if half == SUCCESS_VALUE => self.collect(on.receiver, half, found),
            Adapter::Fails => {
                if let Some(argument) = on.argument {
                    let node = closure(argument).map_or(argument, |(_, body)| body);
                    found.push(Source { node, half, value: true });
                }
            }
        }
    }

    /// What the argument of an adapter makes of the `taken` half of its receiver: the body alone of
    /// a closure that does not read its parameter, else the whole call.
    fn applied<'a>(
        &'a self,
        on: &Adapted<'a>,
        taken: &'static str,
        result: Option<&'static str>,
        half: &'static str,
        found: &mut Vec<Source<'a>>,
    ) {
        if let Some((false, body)) = on.argument.and_then(closure) {
            match result {
                Some(of) => self.collect(body, of, found),
                None => found.push(Source { node: body, half, value: true }),
            }
        } else {
            found.push(Source { node: on.call, half, value: true });
            let mut receiver = Vec::new();
            self.collect(on.receiver, taken, &mut receiver);
            found.extend(receiver.into_iter().map(|source| Source { value: false, ..source }));
        }
    }
}

/// The marks of what a body gives to its caller.
impl Variables {
    /// The marks of a value that a body gives back: what each half of it comes from.
    pub(super) fn marks(&self, value: &SyntaxNode) -> Vec<FlowSite> {
        let written = written_half(value);
        let mut marks = Vec::new();
        for half in [SUCCESS_VALUE, ERROR_VALUE] {
            if written.is_none_or(|written| written == half) {
                self.sources(value, half).iter().for_each(|source| marks.push(mark(half, source)));
            }
        }
        marks
    }

    /// The marks of a value whose error a body passes on to its caller.
    pub(super) fn passed_on(&self, value: &SyntaxNode) -> Vec<FlowSite> {
        self.sources(value, ERROR_VALUE).iter().map(|source| mark(ERROR_VALUE, source)).collect()
    }
}

struct Adapted<'a> {
    call: &'a SyntaxNode,
    receiver: &'a SyntaxNode,
    argument: Option<&'a SyntaxNode>,
}

fn mark(half: &str, source: &Source<'_>) -> FlowSite {
    let mut site = marker(if source.value { RESULT_VALUE } else { RESULT_TAKEN }, source.node.span);
    half.clone_into(&mut site.qualifier);
    site.annotations.push(source.half.to_owned());
    site
}

/// The half that a value written as `Ok(..)` or `Err(..)` is.
fn written_half(value: &SyntaxNode) -> Option<&'static str> {
    let callee = text(value.children.first()?);
    value.children.get(1).filter(|open| is_token(open, "'('"))?;
    match callee.as_str() {
        "Ok" | "Result::Ok" => Some(SUCCESS_VALUE),
        "Err" | "Result::Err" => Some(ERROR_VALUE),
        _ => None,
    }
}

/// `value` without the borrows, parentheses and `.await` around it.
pub(super) fn unwrapped(value: &SyntaxNode) -> &SyntaxNode {
    let parts = &value.children;
    let inner = match parts.as_slice() {
        [and, inner] if is_token(and, "'&'") => Some(inner),
        [and, _, inner] if is_token(and, "'&'") => Some(inner),
        [open, inner, _] if is_token(open, "'('") => Some(inner),
        [inner, dot, awaited] if is_token(dot, "'.'") && text(awaited) == "await" => Some(inner),
        _ => None,
    };
    inner.map_or(value, unwrapped)
}

/// The name, receiver and first argument of a method call.
pub(super) fn method_call(node: &SyntaxNode) -> Option<(String, &SyntaxNode, Option<&SyntaxNode>)> {
    let parts = &node.children;
    let method = parts.len() >= METHOD_CALL_PARTS && is_token(&parts[1], "'.'") && parts[2].kind == "pathExprSegment";
    let argument = || child(node, "callParams").and_then(|p| child(p, "expression"));
    method.then(|| (text(&parts[2]), &parts[0], argument()))
}

/// Whether the closure `argument` reads one of its parameters, and its body.
fn closure(argument: &SyntaxNode) -> Option<(bool, &SyntaxNode)> {
    let written = argument.children.first().filter(|c| c.kind == "closureExpression")?;
    let body = written.children.last()?;
    let mut names = Vec::new();
    if let Some(parameters) = child(written, "closureParameters") {
        bound_names(parameters, &mut names);
    }
    Some((names.iter().any(|name| super::outcomes::mentions(body, name) > 0), body))
}

fn bound_names(node: &SyntaxNode, found: &mut Vec<String>) {
    if node.kind == "identifierPattern" {
        found.extend(find(node, "identifier").map(text));
    }
    node.children.iter().for_each(|c| bound_names(c, found));
}

fn is_call(value: &SyntaxNode) -> bool {
    let inner = unwrapped(value);
    match inner.children.as_slice() {
        [value, mark] if is_token(mark, "'?'") => is_call(value),
        parts => parts.last().is_some_and(|last| is_token(last, "')'")),
    }
}

/// How often each name is declared, and whether one of them is `mut`.
fn declarations(node: &SyntaxNode, found: &mut HashMap<String, (usize, bool)>) {
    if node.kind == "identifierPattern"
        && let Some(name) = find(node, "identifier")
    {
        let entry = found.entry(text(name)).or_default();
        entry.0 += 1;
        entry.1 |= node.children.iter().any(|c| is_token(c, "'mut'"));
    }
    node.children.iter().for_each(|c| declarations(c, found));
}

/// The values written to each plain name, and where its `let` starts; none for a name that a
/// pattern of several names writes.
type Writes = HashMap<String, Option<(Vec<SyntaxNode>, Span)>>;

fn collect_writes(node: &SyntaxNode, found: &mut Writes) {
    let parts = &node.children;
    if node.kind == "letStatement" {
        let_write(node, found);
    } else if parts.len() == ASSIGNMENT_PARTS && is_token(&parts[1], "'='") {
        let target = text(&parts[0]);
        if let Some(Some((writes, _))) = found.get_mut(&target) {
            writes.push(parts[2].clone());
        } else {
            mentioned(&parts[0]).into_iter().for_each(|name| {
                found.insert(name, None);
            });
        }
    }
    node.children.iter().for_each(|c| collect_writes(c, found));
}

fn let_write(node: &SyntaxNode, found: &mut Writes) {
    let Some(pattern) = child(node, "patternNoTopAlt") else {
        return;
    };
    let value = node.children.iter().position(|p| is_token(p, "'='")).and_then(|at| node.children.get(at + 1));
    let name = find(pattern, "identifier").map(text);
    let Some(name) = name.filter(|name| text(pattern).ends_with(name.as_str())) else {
        return;
    };
    // a `let else` and a block, `if`, `match` or loop value are not one value
    let plain = child(node, "blockExpression").is_none()
        && value.is_none_or(|v| v.children.first().is_none_or(|c| c.kind != "expressionWithBlock"));
    let writes = plain.then(|| (value.into_iter().cloned().collect(), node.span));
    found.insert(name, writes);
}

/// Whether `name` is lent mutably to a call, which may write it.
fn lent(node: &SyntaxNode, name: &str) -> bool {
    node.kind == "callParams" && node.children.iter().any(|c| text(c) == format!("&mut{name}"))
        || node.children.iter().any(|c| lent(c, name))
}

/// The names of the values that `node` reads.
fn mentioned(node: &SyntaxNode) -> Vec<String> {
    if node.kind == "identifier" {
        return vec![text(node)];
    }
    node.children.iter().flat_map(mentioned).collect()
}

/// Whether `node` reads a name before its last write in `ends`: that of a variable outside the body,
/// as in the `let x = &x` of a closure, which following the writes would never leave.
fn reads_outer(node: &SyntaxNode, ends: &HashMap<String, usize>) -> bool {
    match node.kind.as_str() {
        "identifierPattern" => false,
        "identifier" => ends.get(&text(node)).is_some_and(|end| node.span.start_offset() < *end),
        _ => node.children.iter().any(|c| reads_outer(c, ends)),
    }
}

/// The names that an `if x != <constant> { return }` holds to the constant for the rest of its
/// block.
fn collect_checks(node: &SyntaxNode, found: &mut Vec<(String, usize, usize)>) {
    if node.kind == "blockExpression"
        && let Some(statements) = child(node, "statements")
    {
        for statement in &statements.children {
            if let Some(name) = checked(statement) {
                found.push((name, statement.span.end_offset(), node.span.end_offset()));
            }
        }
    }
    node.children.iter().for_each(|c| collect_checks(c, found));
}

fn checked(statement: &SyntaxNode) -> Option<String> {
    let branch = if_of(statement)?;
    let condition = child(branch, "expression")?;
    let block = child(branch, "blockExpression")?;
    let last = child(block, "statements")?.children.last()?;
    let leaves = LEAVES.iter().any(|jump| text(last).starts_with(jump));
    let otherwise = branch.children.iter().any(|c| is_token(c, "'else'"));
    (leaves && !otherwise).then(|| compared(condition)).flatten()
}

fn if_of(node: &SyntaxNode) -> Option<&SyntaxNode> {
    if node.kind == "ifExpression" {
        return Some(node);
    }
    match node.children.as_slice() {
        [only] | [only, _] => if_of(only),
        _ => None,
    }
}

/// The name that `condition` compares unequal to constants, alone or joined by `&&`.
fn compared(condition: &SyntaxNode) -> Option<String> {
    let [left, operator, right] = condition.children.as_slice() else {
        return None;
    };
    match text(operator).as_str() {
        "&&" => compared(left).filter(|name| compared(right).as_ref() == Some(name)),
        "!=" => {
            let constant = mentioned(right)
                .iter()
                .all(|n| n.starts_with(char::is_uppercase) || CONSTANT_NAMES.contains(&n.as_str()));
            let written = text(left);
            let name = [".as_deref()", ".as_ref()", ".as_str()"]
                .iter()
                .find_map(|view| written.strip_suffix(view))
                .unwrap_or(&written);
            constant.then(|| name.to_owned())
        }
        _ => None,
    }
}
