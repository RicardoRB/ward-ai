//! Generic parameters and function parameters that the item never uses again, or uses once.
use super::Found;
use crate::domain::trees::{child, children, count_tokens, is_token, leaf, leaves, name, text};
use ward_analysis_api::domain::ir::SyntaxNode;

/// How often a lifetime that could be elided is written: in the generics, in the inputs and in the output.
const LIFETIME_USES_WHEN_ELIDABLE: usize = 3;

const LIFETIME: &str = "LIFETIME_OR_LABEL";
const IDENTIFIER: &str = "NON_KEYWORD_IDENTIFIER";

/// The nodes of the given kinds at or below `node`, each with whether a trait or a trait impl
/// encloses it.
fn owners<'a>(
    node: &'a SyntaxNode,
    kinds: &[&str],
    in_trait: bool,
    found: &mut Vec<(&'a SyntaxNode, bool)>,
) {
    if kinds.contains(&node.kind.as_str()) {
        found.push((node, in_trait));
    }
    let inside = in_trait || node.kind == "trait_" || node.kind == "traitImpl";
    node.children
        .iter()
        .for_each(|child| owners(child, kinds, inside, found));
}

fn owned<'a>(root: &'a SyntaxNode, kinds: &[&str]) -> Vec<(&'a SyntaxNode, bool)> {
    let mut found = Vec::new();
    owners(root, kinds, false, &mut found);
    found
}

/// The generic parameters of `owner` of one kind, such as `lifetimeParam`.
fn parameters<'a>(owner: &'a SyntaxNode, kind: &str) -> Vec<&'a SyntaxNode> {
    child(owner, "genericParams")
        .into_iter()
        .flat_map(|generics| children(generics, "genericParam"))
        .filter_map(|param| child(param, kind))
        .collect()
}

/// Types in which a named lifetime cannot be written as `'_`, so a lifetime named once there is not single use.
const NAMED_ONLY: [&str; 2] = ["implTraitType", "implTraitTypeOneBound"];

/// How many leaves spell `lifetime` outside the nodes of the `skipped` kinds.
fn named_outside(node: &SyntaxNode, lifetime: &str, skipped: &[&str]) -> usize {
    if skipped.contains(&node.kind.as_str()) {
        return 0;
    }
    let own = usize::from(is_token(node, LIFETIME) && text(node) == lifetime);
    own + node.children.iter().map(|c| named_outside(c, lifetime, skipped)).sum::<usize>()
}

/// The lifetime parameters of the owners that the owner names `wanted` times besides the
/// declaration, not counting a name inside the `skipped` kinds.
fn lifetimes(root: &SyntaxNode, kinds: &[&str], wanted: usize, skipped: &[&str]) -> Vec<Found> {
    owned(root, kinds)
        .into_iter()
        .flat_map(|(owner, _)| {
            parameters(owner, "lifetimeParam")
                .into_iter()
                .filter(move |param| {
                    leaf(param, LIFETIME).is_some_and(|declared| {
                        let spelled = text(declared);
                        count_tokens(owner, LIFETIME, &spelled) == wanted + 1
                            && named_outside(owner, &spelled, skipped) == wanted + 1
                    })
                })
                .map(|param| Found::sure(param.span))
        })
        .collect()
}

/// A lifetime parameter of a function that nothing in the function names.
pub(crate) fn unused_lifetimes(root: &SyntaxNode) -> Vec<Found> {
    lifetimes(root, &["function_"], 0, &[])
}

/// A lifetime parameter of a function or impl that is named once besides its declaration.
pub(crate) fn single_use_lifetimes(root: &SyntaxNode) -> Vec<Found> {
    lifetimes(root, &["function_", "inherentImpl", "traitImpl"], 1, &NAMED_ONLY)
}

/// The type parameters of free and inherent functions whose name nothing else in the function spells.
/// A parameter with a bound is left alone: `fn is_send<T: Send>() {}` exists to check the bound at the call.
/// A function named with a leading `_` is left alone too: `fn _assert<T>() {}` is a type check done by the turbofish at the call.
pub(crate) fn unused_type_parameters(root: &SyntaxNode) -> Vec<Found> {
    owned(root, &["function_"])
        .into_iter()
        .filter(|(_, in_trait)| !in_trait)
        .filter(|(function, _)| child(function, "identifier").is_none_or(|ident| !name(ident).starts_with('_')))
        .flat_map(|(function, _)| {
            parameters(function, "typeParam")
                .into_iter()
                .filter(|param| child(param, "typeParamBounds").is_none())
                .filter(move |param| {
                    child(param, "identifier")
                        .is_some_and(|ident| count_tokens(function, IDENTIFIER, &name(ident)) == 1)
                })
                .map(|param| Found::sure(param.span))
        })
        .collect()
}

/// The `identifierPattern` that a parameter binds as a whole, if it is a plain name.
fn bound_name(param: &SyntaxNode) -> Option<&SyntaxNode> {
    let pattern = child(child(param, "functionParamPattern")?, "pattern")?;
    let plain = child(child(pattern, "patternNoTopAlt")?, "patternWithoutRange")?;
    child(plain, "identifierPattern")
}

/// A function parameter `_a` next to a parameter `a`.
pub(crate) fn duplicate_underscore_argument(root: &SyntaxNode) -> Vec<Found> {
    let mut found = Vec::new();
    for (function, _) in owned(root, &["function_"]) {
        let names: Vec<(String, &SyntaxNode)> = child(function, "functionParameters")
            .into_iter()
            .flat_map(|params| children(params, "functionParam"))
            .filter_map(bound_name)
            .filter_map(|pattern| Some((name(child(pattern, "identifier")?), pattern)))
            .collect();
        for (spelled, pattern) in &names {
            let twin = spelled.strip_prefix('_').filter(|rest| !rest.is_empty());
            if twin.is_some_and(|rest| names.iter().any(|(other, _)| other == rest)) {
                found.push(Found::sure(pattern.span));
            }
        }
    }
    found
}

/// A function whose only generic parameter is a lifetime that one reference parameter and the returned type name:
/// the elision rules give the output that lifetime, so the parameter can go. A lifetime the output spells inside the
/// arguments of a path (`Parser<'a>`) is left alone: dropping it needs `'_`, which is another lint.
/// The finding is sure only when no input type can hide a second lifetime (`&'a Doc` where `Doc<'x>` has one).
pub(crate) fn needless_lifetimes(root: &SyntaxNode) -> Vec<Found> {
    let declared = declared_types(root);
    owned(root, &["function_"])
        .into_iter()
        .filter_map(|(function, _)| needless_lifetime(function, &declared))
        .collect()
}

/// Types that carry no lifetime parameter, whatever the file declares about them.
const WITHOUT_LIFETIME: [&str; 29] = [
    "str", "bool", "char", "u8", "u16", "u32", "u64", "u128", "usize", "i8", "i16", "i32", "i64", "i128", "isize", "f32",
    "f64", "String", "Vec", "Option", "Result", "Box", "Rc", "Arc", "HashMap", "HashSet", "BTreeMap", "BTreeSet", "VecDeque",
];

/// The types the file declares, each with whether it takes a lifetime parameter.
fn declared_types(root: &SyntaxNode) -> Vec<(String, bool)> {
    let mut found = Vec::new();
    declarations(root, &mut found);
    found
}

fn declarations(node: &SyntaxNode, found: &mut Vec<(String, bool)>) {
    if matches!(node.kind.as_str(), "structStruct" | "tupleStruct" | "enumeration" | "union_" | "typeAlias" | "trait_")
        && let Some(ident) = child(node, "identifier")
    {
        let lifetime = child(node, "genericParams").is_some_and(|generics| leaf(generics, LIFETIME).is_some());
        found.push((name(ident), lifetime));
    }
    node.children.iter().for_each(|c| declarations(c, found));
}

/// Whether every type an input names is known to take no lifetime.
fn inputs_hide_no_lifetime(node: &SyntaxNode, declared: &[(String, bool)]) -> bool {
    let known = |segment: &SyntaxNode| {
        child(segment, "pathIdentSegment")
            .and_then(|path| child(path, "identifier"))
            .map(name)
            .is_some_and(|spelled| {
                WITHOUT_LIFETIME.contains(&spelled.as_str())
                    || declared.iter().any(|(declared_name, lifetime)| *declared_name == spelled && !lifetime)
            })
    };
    (node.kind != "typePathSegment" || known(node)) && node.children.iter().all(|c| inputs_hide_no_lifetime(c, declared))
}

/// How many times `lifetime` is written as an argument of a path below `node`.
fn lifetime_arguments(node: &SyntaxNode, lifetime: &str) -> usize {
    if node.kind == "genericArgsLifetimes" {
        return count_tokens(node, LIFETIME, lifetime);
    }
    node.children.iter().map(|c| lifetime_arguments(c, lifetime)).sum()
}

fn needless_lifetime(function: &SyntaxNode, declared: &[(String, bool)]) -> Option<Found> {
    let generics = child(function, "genericParams")?;
    let mut declared_params = children(generics, "genericParam");
    let only = declared_params.next().filter(|_| declared_params.next().is_none())?;
    let spelled = text(leaf(child(only, "lifetimeParam")?, LIFETIME)?);
    let inputs = child(function, "functionParameters")?;
    let output = child(function, "functionReturnType")?;
    let named = |node: &SyntaxNode, wanted: usize| count_tokens(node, LIFETIME, &spelled) == wanted;
    let elidable = child(function, "whereClause").is_none()
        && named(function, LIFETIME_USES_WHEN_ELIDABLE)
        && named(inputs, 1)
        && named(output, 1)
        && lifetime_arguments(output, &spelled) == 0
        && count_tokens(inputs, "'&'", "&") == 1
        && only_lifetime_of(inputs)
        && on_reference(inputs, &spelled);
    elidable.then(|| {
        if inputs_hide_no_lifetime(inputs, declared) { Found::sure(only.span) } else { Found::unsure(only.span) }
    })
}

/// Whether the inputs spell one lifetime and nothing else that elides one, such as `'_`: a second input lifetime stops the elision.
fn only_lifetime_of(inputs: &SyntaxNode) -> bool {
    let mut tokens = Vec::new();
    leaves(inputs, &mut tokens);
    tokens.iter().filter(|t| t.kind == LIFETIME || text(t).starts_with("'_")).count() == 1
}

/// Whether `lifetime` is written on a reference of `node`, as in `&'a str`, not inside a path such as `Parser<'a>`.
fn on_reference(node: &SyntaxNode, lifetime: &str) -> bool {
    let borrowed = matches!(node.kind.as_str(), "referenceType" | "shorthandSelf")
        && child(node, "lifetime").is_some_and(|l| text(l) == lifetime);
    borrowed || node.children.iter().any(|c| on_reference(c, lifetime))
}

/// How many places of a signature part take a lifetime that is a name or `&`: each reference, and each lifetime
/// written in the arguments of a path.
fn lifetime_places(node: &SyntaxNode) -> usize {
    let mut tokens = Vec::new();
    leaves(node, &mut tokens);
    let references: usize = tokens.iter().map(|t| usize::from(t.kind == "'&'") + 2 * usize::from(t.kind == "'&&'")).sum();
    references + path_lifetimes(node, None)
}

/// How many lifetimes, or those that spell `only`, the generic arguments of paths below `node` write.
fn path_lifetimes(node: &SyntaxNode, only: Option<&str>) -> usize {
    if node.kind == "genericArgs" {
        let mut tokens = Vec::new();
        leaves(node, &mut tokens);
        return tokens.iter().filter(|t| t.kind == LIFETIME && only.is_none_or(|l| text(t) == l)).count();
    }
    node.children.iter().map(|c| path_lifetimes(c, only)).sum()
}

/// Whether a part of a signature holds a type that hides how it names a lifetime.
fn has_opaque_type(node: &SyntaxNode) -> bool {
    matches!(node.kind.as_str(), "implTraitType" | "implTraitTypeOneBound" | "bareFunctionType")
        || node.children.iter().any(has_opaque_type)
}

/// A function lifetime that the elision rules would give back as `'_`: it is named once in the inputs, in the
/// arguments of a path, and at most in the output.
fn elidable_in_function(function: &SyntaxNode) -> Vec<Found> {
    let (Some(inputs), Some(generics)) = (child(function, "functionParameters"), child(function, "genericParams")) else {
        return Vec::new();
    };
    let output = child(function, "functionReturnType");
    if has_opaque_type(function) {
        return Vec::new();
    }
    let params = children(inputs, "functionParam").count() + children(inputs, "selfParam").count();
    children(generics, "genericParam")
        .filter_map(|param| child(param, "lifetimeParam"))
        .filter(|param| param.children.len() == 1)
        .filter_map(|param| leaf(param, LIFETIME).map(|declared| (param, text(declared))))
        .filter(|(_, spelled)| {
            let (named_in, named_out) = (count_tokens(inputs, LIFETIME, spelled), output.map_or(0, |o| count_tokens(o, LIFETIME, spelled)));
            let one_input_place = named_out == 0 || lifetime_places(inputs) == 1;
            named_in == 1
                && count_tokens(function, LIFETIME, spelled) == 1 + named_in + named_out
                && path_lifetimes(inputs, Some(spelled)) + output.map_or(0, |o| path_lifetimes(o, Some(spelled))) > 0
                && one_input_place
                && (named_out == 0 || params == 1)
        })
        .map(|(param, _)| Found::sure(param.span))
        .collect()
}

/// An impl lifetime that the header names once and the items never use.
fn elidable_in_impl(block: &SyntaxNode) -> Vec<Found> {
    let Some(generics) = child(block, "genericParams") else { return Vec::new() };
    children(generics, "genericParam")
        .filter_map(|param| child(param, "lifetimeParam"))
        .filter(|param| param.children.len() == 1)
        .filter_map(|param| leaf(param, LIFETIME).map(|declared| (param, text(declared))))
        .filter(|(_, spelled)| {
            let header = || block.children.iter().filter(|c| c.kind != "associatedItem");
            let named: usize = header().map(|c| count_tokens(c, LIFETIME, spelled)).sum();
            named == 2 && count_tokens(block, LIFETIME, spelled) == 2 && !header().any(has_opaque_type)
        })
        .map(|(param, _)| Found::sure(param.span))
        .collect()
}

/// A lifetime parameter of a function or impl that `'_` would replace.
pub(crate) fn elidable_lifetime_names(root: &SyntaxNode) -> Vec<Found> {
    owned(root, &["function_", "inherentImpl", "traitImpl"])
        .into_iter()
        .flat_map(|(owner, _)| if owner.kind == "function_" { elidable_in_function(owner) } else { elidable_in_impl(owner) })
        .collect()
}
