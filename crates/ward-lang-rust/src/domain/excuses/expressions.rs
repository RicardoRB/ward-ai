//! The excuses of the rules that suggest a shorter expression, which a fact of the source can rule out.
use super::declared::{Typer, head, referred};
use super::{Place, at_places, attributes, place};
use crate::domain::trees::{all, child, children, find, name, text};
use std::collections::BTreeSet;
use ward_analysis_api::domain::ir::SyntaxNode;

/// The places of `matched` that `excused` says to leave out.
fn leave_out<'a>(
    root: &'a SyntaxNode,
    matched: &BTreeSet<Place>,
    mut excused: impl FnMut(&'a SyntaxNode, &[&'a SyntaxNode]) -> bool,
) -> BTreeSet<Place> {
    let mut out = BTreeSet::new();
    at_places(root, matched, &mut |node, above| {
        if node.kind == "expression" && excused(node, above) {
            out.insert(place(node));
        }
    });
    out
}

/// The receiver and the name of a method call.
fn method(node: &SyntaxNode) -> Option<(&SyntaxNode, String)> {
    let [receiver, dot, segment, ..] = node.children.as_slice() else { return None };
    (text(dot) == ".").then(|| (receiver, find(segment, "identifier").map(name).unwrap_or_default()))
}

/// `pointer.as_ptr() as *mut T` of a `NonNull`, whose `as_ptr` already gives a `*mut`.
pub fn as_ptr_cast_mut(root: &SyntaxNode, matched: &BTreeSet<Place>) -> BTreeSet<Place> {
    let mut typer = Typer::of(root);
    leave_out(root, matched, |node, above| {
        let receiver = node.children.first().and_then(method).map(|(receiver, _)| receiver);
        receiver.is_some_and(|one| typer.type_of(one, above).is_some_and(|ty| head(&ty) == "NonNull"))
    })
}

/// `a = a - b` where nothing shows that the type has `-=`: a type of its own can have `Sub` without `SubAssign`.
pub fn assign_op_pattern(root: &SyntaxNode, matched: &BTreeSet<Place>) -> BTreeSet<Place> {
    let mut typer = Typer::of(root);
    let assignable: BTreeSet<String> = all_impls(root)
        .into_iter()
        .filter_map(|one| child(one, "typePath").map(|path| (text(path), child(one, "type_"))))
        .filter(|(path, _)| path.contains("Assign"))
        .filter_map(|(_, ty)| ty.map(|ty| head(&super::declared::type_text(ty)).to_owned()))
        .collect();
    leave_out(root, matched, |node, above| {
        let [left, _, right] = node.children.as_slice() else { return false };
        let [_, _, operand] = right.children.as_slice() else { return false };
        let primitive = |ty: &str| {
            matches!(
                ty,
                "u8" | "u16" | "u32" | "u64" | "u128" | "usize" | "i8" | "i16" | "i32" | "i64" | "i128" | "isize" | "f32" | "f64" | "bool" | "{integer}" | "Duration" | "Instant"
            )
        };
        let number = find(operand, "literalExpression").is_some_and(|one| text(one) == text(operand));
        let known = [left, operand].into_iter().any(|one| {
            typer.type_of(one, above).is_some_and(|ty| {
                primitive(head(&ty)) || head(&ty) == "String" || assignable.contains(head(&ty))
            })
        });
        !number && !known
    })
}

fn all_impls(root: &SyntaxNode) -> Vec<&SyntaxNode> {
    all(root, "traitImpl")
}

/// `target = source.clone()` where nothing shows that `clone_from` of the type reuses the old value: a derived
/// `Clone` has the default `clone_from`, which clones and assigns.
pub fn assigning_clones(root: &SyntaxNode, matched: &BTreeSet<Place>) -> BTreeSet<Place> {
    let mut typer = Typer::of(root);
    leave_out(root, matched, |node, above| {
        let reuses = |ty: String| {
            let held = referred(&ty).strip_prefix("Option<").and_then(|one| one.strip_suffix('>')).unwrap_or(&ty);
            matches!(head(held), "String" | "Vec" | "VecDeque" | "HashMap" | "HashSet" | "BinaryHeap" | "PathBuf" | "OsString")
        };
        !node.children.first().is_some_and(|target| typer.type_of(target, above).is_some_and(reuses))
    })
}

/// `8 * size_of::<T>()` of a pointer, a reference, an array or a tuple, which have no `BITS`.
pub fn manual_bit_width(root: &SyntaxNode, matched: &BTreeSet<Place>) -> BTreeSet<Place> {
    leave_out(root, matched, |node, _| {
        find(node, "genericArgs")
            .and_then(|arguments| find(arguments, "type_"))
            .is_some_and(|ty| text(ty).starts_with(['*', '&', '[', '(']))
    })
}

/// `receiver.map(..)` of a `Poll`, which has no `inspect`: the receiver is the call of a `poll` method, or of a
/// function of the file that returns a `Poll`.
pub fn manual_inspect(root: &SyntaxNode, matched: &BTreeSet<Place>) -> BTreeSet<Place> {
    let mut typer = Typer::of(root);
    leave_out(root, matched, |node, above| {
        let Some((receiver, _)) = method(node) else { return false };
        let polls = method(receiver).is_some_and(|(_, called)| called.starts_with("poll"))
            || receiver.children.first().is_some_and(|callee| text(callee).starts_with("poll"));
        polls || typer.type_of(receiver, above).is_some_and(|ty| head(&ty) == "Poll")
    })
}

/// `result.ok().expect(..)` where the error is a type parameter without `Debug`: `Result::expect` needs it.
pub fn ok_expect(root: &SyntaxNode, matched: &BTreeSet<Place>) -> BTreeSet<Place> {
    let mut typer = Typer::of(root);
    leave_out(root, matched, |node, above| {
        let Some((ok, _)) = method(node) else { return false };
        let Some((mut result, _)) = method(ok) else { return false };
        while let Some((inner, called)) = method(result)
            && matches!(called.as_str(), "as_ref" | "as_mut" | "as_deref")
        {
            result = inner;
        }
        let ty = typer.type_of(result, above).or_else(|| shadowed_parameter(result, above));
        let Some(ty) = ty.map(|ty| associated(&ty, above)) else { return false };
        error_type(&ty).is_some_and(|error| without_debug(&error, above))
    })
}

/// The written type of the parameter that `let name = name.as_mut()...` shadows, for the `name` it reads.
fn shadowed_parameter(value: &SyntaxNode, above: &[&SyntaxNode]) -> Option<String> {
    let read = text(value);
    let shadows = above.iter().rev().find(|one| one.kind == "letStatement");
    shadows.filter(|one| child(one, "patternNoTopAlt").is_some_and(|pattern| text(pattern) == read))?;
    let function = above.iter().rev().find(|one| one.kind == "function_")?;
    all(function, "functionParamPattern")
        .into_iter()
        .find(|one| child(one, "pattern").is_some_and(|pattern| text(pattern) == read))
        .and_then(|one| child(one, "type_"))
        .map(text)
}

/// The written type that `&Self::Name` stands for in the impl around the node, else the type as it is.
fn associated(ty: &str, above: &[&SyntaxNode]) -> String {
    let ty = ty.trim_start_matches('&').trim_start_matches("mut");
    let Some(alias) = ty.strip_prefix("Self::") else { return ty.to_owned() };
    above
        .iter()
        .rev()
        .find(|one| one.kind == "traitImpl")
        .into_iter()
        .flat_map(|block| all(block, "typeAlias"))
        .find(|one| child(one, "identifier").is_some_and(|id| name(id) == alias))
        .and_then(|one| child(one, "type_"))
        .map_or_else(|| ty.to_owned(), text)
}

/// The second argument of a written `Result<T,E>`.
fn error_type(ty: &str) -> Option<String> {
    let arguments = ty.strip_prefix("Result<")?.strip_suffix('>')?;
    let mut depth = 0_i32;
    for (at, c) in arguments.char_indices() {
        match c {
            '<' | '(' | '[' => depth += 1,
            '>' | ')' | ']' => depth -= 1,
            ',' if depth == 0 => return Some(arguments[at + 1..].to_owned()),
            _ => {}
        }
    }
    None
}

/// Whether `error` is a type parameter of an item around the node that no bound of that item requires `Debug` of.
fn without_debug(error: &str, above: &[&SyntaxNode]) -> bool {
    above.iter().any(|one| {
        let parameters = child(one, "genericParams");
        let declares = parameters.is_some_and(|all_of| {
            all(all_of, "typeParam").into_iter().any(|one| child(one, "identifier").is_some_and(|id| name(id) == error))
        });
        declares
            && !children(one, "genericParams")
                .chain(children(one, "whereClause"))
                .any(|bounds| text(bounds).contains("Debug") || text(bounds).contains("Error"))
    }) && !above.iter().any(|one| attributes(one).any(|name| name == "derive"))
}
