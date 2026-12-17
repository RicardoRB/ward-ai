//! The expression lints of #1281, decided by the types and call targets the compiler gives: each
//! reports a place only where the types make it true, and nothing where a type is unknown.
use super::shapes::{binary, call, every, method_call, unwrapped};
use super::{EXPRESSIONS, FactCheck};
use crate::domain::trees::{child, children, name, text};
use ward_analysis_api::domain::ir::{Span, SyntaxNode};
use ward_analysis_api::domain::types::{CallTarget, TypeRef, UnitTypeFacts};
use ward_analysis_engine::domain::check::RuleCheck;

/// The type of `node` with the references around it taken off, and how many there were.
fn peeled<'a>(types: &'a UnitTypeFacts, node: &SyntaxNode) -> Option<(&'a TypeRef, usize)> {
    let mut current = types.type_of(&node.span)?;
    let mut depth = 0;
    while matches!(current.name.as_str(), "&" | "&mut") {
        current = current.arguments.first()?;
        depth += 1;
    }
    Some((current, depth))
}

fn declared_in(target: &CallTarget, owner: &str) -> bool {
    target.declaring_type.as_ref().is_some_and(|declared| declared.name == owner)
}

/// Whether the target is a method of the trait, or of an implementation of it.
fn of_trait(target: &CallTarget, owner: &str) -> bool {
    target.annotations.iter().any(|note| note.strip_prefix("trait-fn:") == Some(owner))
}

/// The arguments of a call or a method call.
fn arguments(node: &SyntaxNode) -> Vec<&SyntaxNode> {
    call(node).map(|c| c.arguments).or_else(|| method_call(node).map(|m| m.arguments)).unwrap_or_default()
}

/// Every node of `kinds` that carries a note the finder accepts.
fn noted(root: &SyntaxNode, types: &UnitTypeFacts, kinds: &[&str], accepts: fn(&str) -> bool) -> Vec<Span> {
    let mut found = Vec::new();
    collect_noted(root, types, kinds, accepts, &mut found);
    found
}

fn collect_noted(node: &SyntaxNode, types: &UnitTypeFacts, kinds: &[&str], accepts: fn(&str) -> bool, found: &mut Vec<Span>) {
    if kinds.contains(&node.kind.as_str()) && types.at(&node.span).annotations.iter().any(|note| accepts(note)) {
        found.push(node.span);
    }
    node.children.iter().for_each(|c| collect_noted(c, types, kinds, accepts, found));
}

/// `pointer.add(n)` and the like on a pointer to a type of no size, which never moves it.
#[must_use]
pub fn zst_offset(message: String) -> Box<dyn RuleCheck> {
    FactCheck::boxed(message, &EXPRESSIONS, |root, types| noted(root, types, &["expression"], |note| note == "zst-pointee"))
}

/// `try_into()` or `try_from(..)` between types that have `From`, whose error can never be.
#[must_use]
pub fn unnecessary_fallible_conversions(message: String) -> Box<dyn RuleCheck> {
    FactCheck::boxed(message, &EXPRESSIONS, |root, types| noted(root, types, &["expression"], |note| note == "infallible-conversion"))
}

/// A `ref` binding of a value that is a reference already.
#[must_use]
pub fn ref_binding_to_reference(message: String) -> Box<dyn RuleCheck> {
    FactCheck::boxed(message, &["identifierPattern"], |root, types| noted(root, types, &["identifierPattern"], |note| note == "ref-binding-to-reference"))
}

/// A function that returns a `Result` whose error type is large.
#[must_use]
pub fn result_large_err(message: String) -> Box<dyn RuleCheck> {
    FactCheck::boxed(message, &["type_"], |root, types| noted(root, types, &["type_"], |note| note.starts_with("large-error:")))
}

/// A parameter of a trait method implementation that is named otherwise than in the trait.
#[must_use]
pub fn renamed_function_params(message: String) -> Box<dyn RuleCheck> {
    FactCheck::boxed(message, &["identifierPattern"], |root, types| noted(root, types, &["identifierPattern"], |note| note.starts_with("renamed-param:")))
}

fn is_mutex_lock(node: &SyntaxNode, types: &UnitTypeFacts) -> bool {
    let Some(lock) = method_call(node).filter(|m| m.name == "lock" && m.arguments.is_empty()) else { return false };
    if !types.call_target(&node.span).is_some_and(|target| declared_in(target, "Mutex")) {
        return false;
    }
    let mut held = types.type_of(&lock.receiver.span);
    let mut references = 0;
    while let Some(ty) = held.filter(|ty| ty.name == "&mut") {
        held = ty.arguments.first();
        references += 1;
    }
    references > 0 && held.is_some_and(|ty| ty.name == "Mutex")
}

/// `lock()` on a `&mut Mutex`, where `get_mut()` reaches the value without taking the lock.
#[must_use]
pub fn mut_mutex_lock(message: String) -> Box<dyn RuleCheck> {
    FactCheck::boxed(message, &EXPRESSIONS, |root, types| every(root, "expression").into_iter().filter(|node| is_mutex_lock(node, types)).map(|node| node.span).collect())
}

/// The type a `NonZero` holds, when `node` is its `get()`.
fn non_zero_get<'a>(types: &'a UnitTypeFacts, node: &SyntaxNode) -> Option<&'a TypeRef> {
    let get = method_call(node).filter(|m| m.name == "get" && m.arguments.is_empty())?;
    if !types.call_target(&node.span).is_some_and(|target| declared_in(target, "NonZero")) {
        return None;
    }
    let (held, _) = peeled(types, get.receiver)?;
    held.arguments.first().filter(|inner| held.name == "NonZero" && inner.primitive)
}

fn is_unsigned(ty: &TypeRef) -> bool {
    ty.name.starts_with('u')
}

/// The methods that `NonZero` has itself, with the same result as on the integer, and whether only the unsigned types have them.
const NON_ZERO_METHODS: [(&str, bool); 5] = [("leading_zeros", false), ("trailing_zeros", false), ("is_power_of_two", true), ("ilog2", true), ("ilog10", true)];

fn needless_get_in(node: &SyntaxNode, types: &UnitTypeFacts) -> Option<Span> {
    if let Some(outer) = method_call(node).filter(|m| m.arguments.is_empty()) {
        let inner = non_zero_get(types, outer.receiver)?;
        let allowed = NON_ZERO_METHODS.iter().any(|(method, unsigned_only)| *method == outer.name && (!unsigned_only || is_unsigned(inner)));
        return allowed.then_some(outer.receiver.span);
    }
    let (left, operator, right) = binary(node)?;
    let inner = non_zero_get(types, unwrapped(right)).filter(|inner| is_unsigned(inner) && matches!(operator.as_str(), "/" | "%"))?;
    types.type_of(&left.span).filter(|ty| *ty == inner).map(|_| unwrapped(right).span)
}

fn collect_non_zero(node: &SyntaxNode, in_const: bool, types: &UnitTypeFacts, found: &mut Vec<Span>) {
    let const_here = in_const
        || matches!(node.kind.as_str(), "constantItem" | "staticItem")
        || (node.kind == "function_" && child(node, "functionQualifiers").is_some_and(|q| q.children.iter().any(|c| c.kind == "'const'")));
    if !const_here && node.kind == "expression" {
        found.extend(needless_get_in(node, types));
    }
    node.children.iter().for_each(|c| collect_non_zero(c, const_here, types, found));
}

/// `nz.get()` followed by a method that `NonZero` has, or divided into an unsigned integer. A `const`
/// context is left out, where the `NonZero` operators are not available.
#[must_use]
pub fn needless_nonzero_get(message: String) -> Box<dyn RuleCheck> {
    FactCheck::boxed(message, &EXPRESSIONS, |root, types| {
        let mut found = Vec::new();
        collect_non_zero(root, false, types, &mut found);
        found
    })
}

fn is_needless_as_deref(node: &SyntaxNode, types: &UnitTypeFacts) -> bool {
    let Some(deref) = method_call(node).filter(|m| matches!(m.name.as_str(), "as_deref" | "as_deref_mut") && m.arguments.is_empty()) else { return false };
    if !types.call_target(&node.span).is_some_and(|target| declared_in(target, "Option")) {
        return false;
    }
    // A plain name given to `as_deref_mut` is reborrowed there and would be moved without it.
    let reborrow = deref.name == "as_deref_mut" && deref.receiver.children.iter().any(|c| c.kind == "pathExpression");
    let (before, after) = (types.type_of(&deref.receiver.span), types.type_of(&node.span));
    !reborrow && before.is_some() && before == after && before.is_some_and(|ty| ty.name == "Option")
}

/// `as_deref()` on an `Option` that gives the same type back.
#[must_use]
pub fn needless_option_as_deref(message: String) -> Box<dyn RuleCheck> {
    FactCheck::boxed(message, &EXPRESSIONS, |root, types| every(root, "expression").into_iter().filter(|node| is_needless_as_deref(node, types)).map(|node| node.span).collect())
}

/// The spans of the receivers and arguments of every method call under `root`.
fn method_operands(root: &SyntaxNode) -> Vec<Span> {
    every(root, "expression").into_iter().filter_map(method_call).flat_map(|m| std::iter::once(m.receiver.span).chain(m.arguments.into_iter().map(|a| a.span))).collect()
}

/// The spans of the bodies of the closures under `root`.
fn closure_bodies(root: &SyntaxNode) -> Vec<Span> {
    every(root, "closureExpression").into_iter().filter_map(|closure| closure.children.last()).map(|body| body.span).collect()
}

fn is_useless_as_ref(node: &SyntaxNode, types: &UnitTypeFacts, operands: &[Span], bodies: &[Span]) -> bool {
    let Some(conversion) = method_call(node).filter(|m| matches!(m.name.as_str(), "as_ref" | "as_mut") && m.arguments.is_empty()) else { return false };
    let from_trait = types.call_target(&node.span).is_some_and(|target| of_trait(target, "AsRef") || of_trait(target, "AsMut"));
    let (Some((from, before)), Some((to, after))) = (peeled(types, conversion.receiver), peeled(types, node)) else { return false };
    let same = from_trait && from == to && before >= after;
    // A conversion that is the receiver or an argument of a method call, or a closure's value that changes the references, is left alone.
    same && !operands.contains(&node.span) && !(before != after && bodies.contains(&node.span))
}

/// `as_ref()` or `as_mut()` that gives the type it was called on.
#[must_use]
pub fn useless_asref(message: String) -> Box<dyn RuleCheck> {
    FactCheck::boxed(message, &EXPRESSIONS, |root, types| {
        let (operands, bodies) = (method_operands(root), closure_bodies(root));
        every(root, "expression").into_iter().filter(|node| is_useless_as_ref(node, types, &operands, &bodies)).map(|node| node.span).collect()
    })
}

fn is_cow_to_owned(node: &SyntaxNode, types: &UnitTypeFacts) -> bool {
    method_call(node).is_some_and(|m| m.name == "to_owned" && m.arguments.is_empty())
        && types.call_target(&node.span).is_some_and(|target| of_trait(target, "ToOwned"))
        && types.type_of(&node.span).is_some_and(|ty| ty.name == "Cow")
}

/// `to_owned()` on a `Cow`, which clones the `Cow` itself and leaves its contents borrowed.
#[must_use]
pub fn suspicious_to_owned(message: String) -> Box<dyn RuleCheck> {
    FactCheck::boxed(message, &EXPRESSIONS, |root, types| every(root, "expression").into_iter().filter(|node| is_cow_to_owned(node, types)).map(|node| node.span).collect())
}

fn is_type_id_on_box(node: &SyntaxNode, types: &UnitTypeFacts) -> bool {
    let Some(asked) = method_call(node).filter(|m| m.name == "type_id" && m.arguments.is_empty()) else { return false };
    types.call_target(&node.span).is_some_and(|target| of_trait(target, "Any"))
        && peeled(types, asked.receiver).is_some_and(|(held, _)| held.name == "Box" && held.arguments.first().is_some_and(|inner| inner.name.starts_with("dyn ")))
}

/// `type_id()` called on a `Box<dyn ..>`, which asks for the type of the box and not of what it holds.
#[must_use]
pub fn type_id_on_box(message: String) -> Box<dyn RuleCheck> {
    FactCheck::boxed(message, &EXPRESSIONS, |root, types| every(root, "expression").into_iter().filter(|node| is_type_id_on_box(node, types)).map(|node| node.span).collect())
}

/// Whether a value of the type is made of integers, characters, booleans, strings, floats and
/// references, arrays and tuples of those only.
fn all_primitive(ty: &TypeRef) -> bool {
    let wrapper = matches!(ty.name.as_str(), "&" | "&mut" | "[]" | "(,)" | "()") || ty.name.starts_with("[;");
    ty.primitive || (wrapper && ty.arguments.iter().all(all_primitive))
}

fn is_stable_sort_of_primitives(node: &SyntaxNode, types: &UnitTypeFacts) -> bool {
    let Some(sort) = method_call(node).filter(|m| m.name == "sort" && m.arguments.is_empty()) else { return false };
    if !types.call_target(&node.span).is_some_and(|target| declared_in(target, "[]")) {
        return false;
    }
    let Some((held, _)) = peeled(types, sort.receiver) else { return false };
    let sequence = matches!(held.name.as_str(), "Vec" | "[]") || held.name.starts_with("[;");
    sequence && held.arguments.first().is_some_and(all_primitive)
}

/// `sort()` on a slice of primitives, where `sort_unstable()` is as good and faster.
#[must_use]
pub fn stable_sort_primitive(message: String) -> Box<dyn RuleCheck> {
    FactCheck::boxed(message, &EXPRESSIONS, |root, types| every(root, "expression").into_iter().filter(|node| is_stable_sort_of_primitives(node, types)).map(|node| node.span).collect())
}

/// The macros that format their arguments, and how many arguments come before the format string.
const FORMAT_MACROS: [(&str, usize); 11] = [
    ("format", 0),
    ("print", 0),
    ("println", 0),
    ("eprint", 0),
    ("eprintln", 0),
    ("panic", 0),
    ("unreachable", 0),
    ("todo", 0),
    ("unimplemented", 0),
    ("write", 1),
    ("writeln", 1),
];

/// What a `{}` of a format string asks for.
#[derive(Debug, PartialEq)]
enum Argument {
    Next,
    Index(usize),
    Named(String),
}

/// The placeholders of a format string that use `Debug`, by argument; none when the string uses
/// widths or precisions taken from arguments, which move the numbering.
fn debug_placeholders(format: &str) -> Option<Vec<Argument>> {
    let mut found = Vec::new();
    let mut rest = format;
    while let Some(open) = rest.find(['{', '}']) {
        let after = &rest[open + 1..];
        if rest[open..].starts_with("{{") || rest[open..].starts_with("}}") {
            rest = &rest[open + 2..];
            continue;
        }
        if rest[open..].starts_with('}') {
            rest = after;
            continue;
        }
        let close = after.find('}')?;
        let (argument, spec) = after[..close].split_once(':').unwrap_or((after[..close].trim(), ""));
        if spec.contains(['$', '*']) {
            return None;
        }
        let argument = argument.trim();
        let parsed = match argument {
            "" => Argument::Next,
            digits if digits.chars().all(|c| c.is_ascii_digit()) => Argument::Index(digits.parse().ok()?),
            other => Argument::Named(other.to_owned()),
        };
        found.push((parsed, spec.ends_with('?')));
        rest = &after[close + 1..];
    }
    // Every placeholder takes its place in the numbering, but only the Debug ones are returned.
    let mut next = 0;
    let numbered: Vec<(Argument, bool)> = found
        .into_iter()
        .map(|(argument, debug)| match argument {
            Argument::Next => {
                next += 1;
                (Argument::Index(next - 1), debug)
            }
            other => (other, debug),
        })
        .collect();
    Some(numbered.into_iter().filter(|(_, debug)| *debug).map(|(argument, _)| argument).collect())
}

/// The text of a plain string literal, without its quotes.
fn literal(expression: &SyntaxNode) -> Option<String> {
    text(expression).strip_prefix('"').and_then(|s| s.strip_suffix('"')).map(str::to_owned)
}

fn is_path_like(ty: &TypeRef) -> bool {
    matches!(ty.name.as_str(), "Path" | "PathBuf" | "OsStr" | "OsString")
}

/// The arguments of the format macro `node` that a `Debug` placeholder formats and that are paths.
fn debugged_paths<'a>(node: &'a SyntaxNode, types: &UnitTypeFacts) -> Vec<&'a SyntaxNode> {
    let Some(skipped) = child(node, "simplePath").map(text).and_then(|macro_name| FORMAT_MACROS.iter().find(|(known, _)| *known == macro_name).map(|(_, skipped)| *skipped)) else { return Vec::new() };
    let body = child(node, "delimTokenTree").unwrap_or(node);
    let expressions: Vec<&SyntaxNode> = children(body, "expression").skip(skipped).collect();
    let Some((format, positional)) = expressions.split_first() else { return Vec::new() };
    let Some(placeholders) = literal(format).as_deref().and_then(debug_placeholders) else { return Vec::new() };
    let format = *format;
    let named = |wanted: &str| children(body, "macroNamedArgument").find(|a| child(a, "identifier").is_some_and(|i| name(i) == wanted)).and_then(|a| child(a, "expression"));
    placeholders
        .iter()
        .filter_map(|argument| match argument {
            Argument::Index(position) => positional.get(*position).copied(),
            Argument::Named(wanted) => named(wanted),
            Argument::Next => None,
        })
        .filter(|argument| peeled(types, argument).is_some_and(|(held, _)| is_path_like(held)))
        .chain(captured_paths(node, format, &placeholders.iter().filter(|argument| matches!(argument, Argument::Named(wanted) if named(wanted).is_none())).collect::<Vec<_>>(), types))
        .collect()
}

/// The format string, when a `Debug` placeholder of it captures a name that is a path (`{path:?}`),
/// which the facts note on the macro call.
fn captured_paths<'a>(node: &SyntaxNode, format: &'a SyntaxNode, placeholders: &[&Argument], types: &UnitTypeFacts) -> Option<&'a SyntaxNode> {
    let notes = &types.at(&node.span).annotations;
    let captured = placeholders.iter().any(|argument| matches!(argument, Argument::Named(wanted) if notes.iter().any(|note| note.strip_prefix("captured-path:") == Some(wanted.as_str()))));
    captured.then_some(format)
}

fn collect_debugged(node: &SyntaxNode, in_debug_impl: bool, types: &UnitTypeFacts, found: &mut Vec<Span>) {
    let debug_here = in_debug_impl || (node.kind == "traitImpl" && child(node, "typePath").map(text).is_some_and(|path| path == "Debug" || path.ends_with("::Debug")));
    if !debug_here && matches!(node.kind.as_str(), "macroInvocation" | "macroInvocationSemi") {
        found.extend(debugged_paths(node, types).into_iter().map(|argument| argument.span));
    }
    node.children.iter().for_each(|c| collect_debugged(c, debug_here, types, found));
}

/// A `Path`, `PathBuf`, `OsStr` or `OsString` formatted with `{:?}` in a format macro, where
/// `display()` shows the text without the quotes and escapes. A name captured inside the format
/// string (`{path:?}`) is reported at the string.
#[must_use]
pub fn unnecessary_debug_formatting(message: String) -> Box<dyn RuleCheck> {
    FactCheck::boxed(message, &["expression", "pathExpression", "literalExpression", "macroInvocationSemi"], |root, types| {
        let mut found = Vec::new();
        collect_debugged(root, false, types, &mut found);
        found
    })
}

fn is_plain_borrow(node: &SyntaxNode) -> Option<&SyntaxNode> {
    match node.children.as_slice() {
        [amp, operand] if node.kind == "expression" && amp.kind == "'&'" && operand.kind == "expression" => Some(operand),
        _ => None,
    }
}

/// Whether no part of the type stands for a type the code does not name here.
fn settled(ty: &TypeRef) -> bool {
    ty.name != "_" && !ty.name.starts_with("dyn ") && ty.arguments.iter().all(settled)
}

/// The arguments of a call to a function whose parameter there is a reference to a settled type,
/// as the argument and the type it points to.
fn reference_parameters<'a>(node: &'a SyntaxNode, types: &'a UnitTypeFacts) -> Vec<(&'a SyntaxNode, &'a TypeRef)> {
    let Some(target) = types.call_target(&node.span).filter(|target| !target.annotations.iter().any(|note| note == "unresolved")) else { return Vec::new() };
    arguments(node)
        .into_iter()
        .enumerate()
        .filter(|(position, _)| !target.annotations.iter().any(|note| *note == format!("generic-param:{position}")))
        .filter_map(|(position, argument)| {
            let parameter = target.parameters.get(position)?;
            let pointee = parameter.arguments.first().filter(|inner| parameter.name == "&" && settled(inner))?;
            Some((argument, pointee))
        })
        .collect()
}

fn needless_borrows(node: &SyntaxNode, types: &UnitTypeFacts) -> Vec<Span> {
    reference_parameters(node, types)
        .into_iter()
        .filter(|(argument, pointee)| {
            let operand = is_plain_borrow(argument).and_then(|operand| types.type_of(&operand.span));
            // The parameter that is a reference to a reference needs the borrow.
            operand.is_some_and(|held| held.name == "&" && !matches!(pointee.name.as_str(), "&" | "&mut"))
        })
        .map(|(argument, _)| argument.span)
        .collect()
}

/// `&x` passed where a reference is wanted, `x` being a shared reference already: the compiler
/// dereferences the borrow right away. Only arguments of calls to functions whose parameter type
/// is named in full are read, so the borrow of a generic argument is left alone.
#[must_use]
pub fn needless_borrow(message: String) -> Box<dyn RuleCheck> {
    FactCheck::boxed(message, &EXPRESSIONS, |root, types| every(root, "expression").into_iter().flat_map(|node| needless_borrows(node, types)).collect())
}

/// The borrowed type that a type owns, for the types of the standard library whose borrowed form
/// is another type, and what a value of the owned type is converted to by each of the methods.
fn borrowed_form(owned: &TypeRef) -> Option<TypeRef> {
    let plain = |name: &str| TypeRef { name: name.to_owned(), arguments: Vec::new(), array_depth: 0, primitive: name == "str" };
    match owned.name.as_str() {
        "String" => Some(plain("str")),
        "PathBuf" => Some(plain("Path")),
        "OsString" => Some(plain("OsStr")),
        "Vec" => Some(TypeRef { name: "[]".to_owned(), arguments: owned.arguments.clone(), array_depth: 0, primitive: false }),
        _ => None,
    }
}

/// The type of the elements that the type `held` of the converted value points to, as the borrowed
/// form it converts to: `str` and `String`, `Path` and `PathBuf`, `[T]`, `[T; N]` and `Vec<T>`.
fn borrowed_of(held: &TypeRef) -> Option<TypeRef> {
    match held.name.as_str() {
        "str" | "Path" | "OsStr" | "[]" => Some(held.clone()),
        other if other.starts_with("[;") => Some(TypeRef { name: "[]".to_owned(), arguments: held.arguments.clone(), array_depth: 0, primitive: false }),
        _ => borrowed_form(held),
    }
}

fn is_owning_conversion(node: &SyntaxNode, types: &UnitTypeFacts) -> Option<TypeRef> {
    let conversion = method_call(node).filter(|m| matches!(m.name.as_str(), "to_owned" | "to_string" | "to_vec" | "to_path_buf" | "to_os_string") && m.arguments.is_empty())?;
    let made = types.type_of(&node.span)?;
    let (held, _) = peeled(types, conversion.receiver)?;
    let wanted = borrowed_form(made)?;
    (borrowed_of(held)? == wanted).then_some(wanted)
}

fn unnecessary_owned(node: &SyntaxNode, types: &UnitTypeFacts) -> Vec<Span> {
    reference_parameters(node, types)
        .into_iter()
        .filter(|(argument, pointee)| {
            let converted = is_plain_borrow(argument).and_then(|operand| is_owning_conversion(operand, types));
            converted.is_some_and(|borrowed| borrowed == **pointee)
        })
        .map(|(argument, _)| argument.span)
        .collect()
}

/// `&s.to_string()`, `&v.to_vec()` and the like passed where the borrowed form (`&str`, `&[T]`,
/// `&Path`) is wanted, which the value it is made from already gives. Only arguments of calls to
/// functions whose parameter type is named in full are read.
#[must_use]
pub fn unnecessary_to_owned(message: String) -> Box<dyn RuleCheck> {
    FactCheck::boxed(message, &EXPRESSIONS, |root, types| every(root, "expression").into_iter().flat_map(|node| unnecessary_owned(node, types)).collect())
}

/// The first place of each top pattern that a reference is matched through without the pattern saying so.
fn first_adjusted(pattern: &SyntaxNode, types: &UnitTypeFacts) -> Option<Span> {
    if pattern.kind == "patternWithoutRange" && types.at(&pattern.span).annotations.iter().any(|note| note.starts_with("pattern:ref")) {
        return Some(pattern.span);
    }
    pattern.children.iter().find_map(|c| first_adjusted(c, types))
}

/// The patterns that start a binding: the one of a `let`, of an `if let` or `while let`, of a
/// function or closure parameter, and the arms of a match, of which only the first that reports does.
fn collect_mismatches(node: &SyntaxNode, types: &UnitTypeFacts, found: &mut Vec<Span>) {
    match node.kind.as_str() {
        "letStatement" => found.extend(child(node, "patternNoTopAlt").and_then(|p| first_adjusted(p, types))),
        "iteratorLoopExpression" => found.extend(child(node, "pattern").and_then(|p| first_adjusted(p, types))),
        "closureParam" => found.extend(child(node, "patternNoTopAlt").and_then(|p| first_adjusted(p, types))),
        "functionParamPattern" => found.extend(child(node, "pattern").and_then(|p| first_adjusted(p, types))),
        "expression" if node.children.first().is_some_and(|c| c.kind == "'let'") => found.extend(child(node, "pattern").and_then(|p| first_adjusted(p, types))),
        "matchArms" => found.extend(children(node, "matchArm").find_map(|arm| child(arm, "pattern").and_then(|p| first_adjusted(p, types)))),
        _ => {}
    }
    node.children.iter().for_each(|c| collect_mismatches(c, types, found));
}

/// A pattern that matches a reference with a pattern of the referent, the compiler dereferencing
/// for it. Of the nested patterns of one pattern, the first that does is reported.
#[must_use]
pub fn pattern_type_mismatch(message: String) -> Box<dyn RuleCheck> {
    FactCheck::boxed(message, &["patternWithoutRange"], |root, types| {
        let mut found = Vec::new();
        collect_mismatches(root, types, &mut found);
        found
    })
}
