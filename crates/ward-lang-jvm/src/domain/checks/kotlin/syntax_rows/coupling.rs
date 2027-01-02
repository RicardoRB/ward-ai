//! The finders that count what a class reaches: the types it names, the types it declares, the
//! types it instantiates, and the paths through a function.
use super::{Options, child, declared, has_modifier, has_token, imported, operand};
use crate::domain::checks::finder_checks::{Hit, TypedHitCheck, TypedHitFind};
use std::collections::BTreeSet;
use ward_analysis_api::domain::ir::{Certainty, SyntaxNode};
use ward_analysis_api::domain::types::{FactKind, UnitTypeFacts};
use ward_analysis_engine::domain::check::{text, visits};
use ward_analysis_engine::domain::rule::{FactNeed, RuleMatch};

/// The largest path count kept; a product above it is cut so it cannot overflow.
const PATH_COUNT_CAP: u64 = 1_000_000_000;

/// The name the type facts give a constructor.
const CONSTRUCTOR: &str = "<init>";
const POSTFIX: &str = "postfixUnaryExpression";
const OPERATION: &str = "postfixUnaryOperation";
const TYPES: [&str; 3] = ["classDeclaration", "objectDeclaration", "typeAlias"];
/// The types every Kotlin file has without an import, and the ones no design reads as a dependency.
const COMMON: [&str; 47] = [
    "Any", "Unit", "Nothing", "Boolean", "Byte", "Short", "Int", "Long", "Float", "Double", "Char", "String",
    "Number", "Array", "IntArray", "LongArray", "ByteArray", "DoubleArray", "BooleanArray", "CharArray", "List",
    "MutableList", "Set", "MutableSet", "Map", "MutableMap", "Collection", "MutableCollection", "Iterable",
    "Sequence", "Pair", "Triple", "Comparable", "Throwable", "Exception", "RuntimeException", "Error",
    "IllegalArgumentException", "IllegalStateException", "UnsupportedOperationException", "Result", "Lazy",
    "StringBuilder", "ArrayList", "HashMap", "HashSet", "Regex",
];

/// What a class reaches by name, split by how sure the name is a type.
#[derive(Default)]
struct Reach {
    /// Names written where only a type can stand.
    types: BTreeSet<String>,
    /// Names written as the call of a capitalized function, which is a constructor by convention.
    calls: BTreeSet<String>,
}

/// The name of a type written as `a.b.C<D>`: the last part, without type arguments.
fn written_name(user: &SyntaxNode) -> Option<String> {
    user.children
        .iter()
        .rfind(|part| part.kind == "simpleUserType")
        .and_then(|part| child(part, "simpleIdentifier"))
        .map(text)
}

/// Collects the names below `node`, leaving the members of nested types to themselves.
fn reach(node: &SyntaxNode, found: &mut Reach, declarations_only: bool) {
    for part in &node.children {
        if matches!(part.kind.as_str(), "classDeclaration" | "objectDeclaration") {
            continue;
        }
        if part.kind == "userType" {
            found.types.extend(written_name(part));
            continue;
        }
        if part.kind == POSTFIX && !declarations_only {
            let named = part.children.first().map(operand).filter(|h| h.kind == "simpleIdentifier").map(text);
            let called = child(part, OPERATION).is_some_and(|op| child(op, "callSuffix").is_some());
            if let Some(name) = named.filter(|name| called && name.starts_with(char::is_uppercase)) {
                found.calls.insert(name);
            }
        }
        reach(part, found, declarations_only);
    }
}

/// The names that are not a dependency of `class`: itself, the types it declares inside, its type
/// parameters and the common types.
fn excluded(class: &SyntaxNode) -> BTreeSet<String> {
    let mut names: BTreeSet<String> = COMMON.iter().map(|n| (*n).to_owned()).collect();
    names.extend(child(class, "simpleIdentifier").map(text));
    names.extend(declared(class, &TYPES));
    names.extend(visits(class, &|kind| kind == "typeParameter").into_iter().filter_map(|v| child(v.node, "simpleIdentifier")).map(text));
    names
}

/// The names a file declares or imports, which a capitalized call surely instantiates.
struct Known {
    declared: BTreeSet<String>,
    imported: BTreeSet<String>,
}

impl Known {
    fn of(root: &SyntaxNode) -> Self {
        Self {
            declared: declared(root, &TYPES).into_iter().collect(),
            imported: imported(root).iter().filter_map(|p| p.rsplit('.').next().map(str::to_owned)).collect(),
        }
    }
}

/// The types of a class that exceed `max`, as `(certain, all)`: the names written as types, and
/// those plus the capitalized calls.
fn counts(known: &Known, class: &SyntaxNode, calls_count: bool) -> (usize, usize) {
    let mut found = Reach::default();
    reach(class, &mut found, !calls_count);
    let out = excluded(class);
    let types: BTreeSet<&String> = found.types.iter().filter(|n| !out.contains(*n)).collect();
    let calls: BTreeSet<&String> = found.calls.iter().filter(|n| !out.contains(*n)).collect();
    let certain_calls = calls.iter().filter(|n| known.declared.contains(**n) || found.types.contains(**n) || known.imported.contains(**n)).count();
    let certain = types.len() + certain_calls;
    let all: BTreeSet<&String> = types.iter().chain(calls.iter()).copied().collect();
    (certain, all.len())
}

fn classes(root: &SyntaxNode, options: &Options, calls_count: bool) -> Vec<RuleMatch> {
    let known = Known::of(root);
    visits(root, &|kind| matches!(kind, "classDeclaration" | "objectDeclaration"))
        .into_iter()
        .filter_map(|visit| {
            let (certain, all) = counts(&known, visit.node, calls_count);
            let (value, certainty) = if certain > options.max {
                (certain, Certainty::High)
            } else if all > options.max {
                (all, Certainty::Low)
            } else {
                return None;
            };
            Some(RuleMatch::at(visit.node.span, options.say(&value.to_string())).with_certainty(certainty))
        })
        .collect()
}

/// A class that names more than `max` other types, in its supertypes, declarations, bodies and
/// constructor calls.
#[must_use]
pub fn class_fan_out_complexity(root: &SyntaxNode, options: &Options) -> Vec<RuleMatch> {
    classes(root, options, true)
}

/// The modifiers of a class that no call of its name instantiates.
const NOT_INSTANTIATED: [&str; 4] = ["abstract", "sealed", "enum", "annotation"];

/// The classes the file declares that a call of their name instantiates.
fn concrete_classes(root: &SyntaxNode) -> BTreeSet<String> {
    visits(root, &|kind| kind == "classDeclaration")
        .into_iter()
        .map(|visit| visit.node)
        .filter(|class| !has_token(class, "interface") && !NOT_INSTANTIATED.iter().any(|word| has_modifier(class, word)))
        .filter_map(|class| child(class, "simpleIdentifier").map(text))
        .collect()
}

/// Each call of a capitalized name below `node`, outside nested types.
fn capitalized_calls<'a>(node: &'a SyntaxNode, found: &mut Vec<(String, &'a SyntaxNode)>) {
    for part in &node.children {
        if matches!(part.kind.as_str(), "classDeclaration" | "objectDeclaration") {
            continue;
        }
        if part.kind == POSTFIX {
            found.extend(called_name(part).filter(|name| name.starts_with(char::is_uppercase)).map(|name| (name, part)));
        }
        capitalized_calls(part, found);
    }
}

/// The name a postfix expression calls first, as `Name(...)` does.
fn called_name(postfix: &SyntaxNode) -> Option<String> {
    let head = postfix.children.first().map(operand).filter(|head| head.kind == "simpleIdentifier")?;
    child(postfix, OPERATION).and_then(|operation| child(operation, "callSuffix"))?;
    Some(text(head))
}

/// Whether the type facts resolve the call to a constructor of a class of that name.
fn constructs(types: &UnitTypeFacts, call: &SyntaxNode, name: &str) -> bool {
    types.call_target(&call.span).is_some_and(|target| {
        let declared = target.declaring_type.as_ref().and_then(|owner| owner.name.rsplit('.').next());
        target.name == CONSTRUCTOR && declared == Some(name)
    })
}

/// The names of the classes that `class` instantiates.
fn instantiated(class: &SyntaxNode, known: &BTreeSet<String>, types: &UnitTypeFacts) -> BTreeSet<String> {
    let out = excluded(class);
    let mut calls = Vec::new();
    capitalized_calls(class, &mut calls);
    calls
        .into_iter()
        .filter(|(name, call)| !out.contains(name) && (known.contains(name) || constructs(types, call, name)))
        .map(|(name, _)| name)
        .collect()
}

/// A class that instantiates more than `max` types. Kotlin writes a constructor call as a plain
/// call, so a capitalized call counts only for a concrete class the file declares, or when the type
/// facts resolve it to a constructor: a factory function or an unknown name is not counted.
#[must_use]
pub fn class_data_abstraction_coupling(max: usize, message: String) -> TypedHitCheck {
    let need = FactNeed::of(&[POSTFIX], &[FactKind::Call]);
    let find: TypedHitFind = Box::new(move |root, types| {
        let known = concrete_classes(root);
        visits(root, &|kind| matches!(kind, "classDeclaration" | "objectDeclaration"))
            .into_iter()
            .filter_map(|visit| {
                let count = instantiated(visit.node, &known, types).len();
                (count > max).then(|| Hit::with(visit.node.span, count.to_string()))
            })
            .collect()
    });
    TypedHitCheck::new(message.replace("{max}", &max.to_string()), need, find)
}

/// A class whose declarations, the types of its properties, parameters, locals and results, name
/// more than `max` other types.
#[must_use]
pub fn coupling_between_objects(root: &SyntaxNode, options: &Options) -> Vec<RuleMatch> {
    visits(root, &|kind| matches!(kind, "classDeclaration" | "objectDeclaration"))
        .into_iter()
        .filter_map(|visit| {
            let mut found = Reach::default();
            reach(visit.node, &mut found, true);
            let out = excluded(visit.node);
            let count = found.types.iter().filter(|n| !out.contains(*n)).count();
            (count > options.max).then(|| RuleMatch::at(visit.node.span, options.say(&count.to_string())))
        })
        .collect()
}

/// The product of two path counts, kept from overflowing.
fn product(left: u64, right: u64) -> u64 {
    left.saturating_mul(right).min(PATH_COUNT_CAP)
}

/// The `&&` and `||` of a condition, outside the code that runs later.
fn logical(node: &SyntaxNode) -> u64 {
    if node.kind == "functionLiteral" {
        return 0;
    }
    u64::from(matches!(node.kind.as_str(), "'&&'" | "'||'")) + node.children.iter().map(logical).sum::<u64>()
}

/// The paths through `node`: the product over what it holds in order, where an `if`, a loop, a
/// `when` and a `try` add the paths of their branches.
fn paths(node: &SyntaxNode) -> u64 {
    let bodies = || node.children.iter().filter(|c| c.kind == "controlStructureBody");
    let conditions: u64 = node.children.iter().filter(|c| !matches!(c.kind.as_str(), "controlStructureBody" | "whenEntry")).map(logical).sum();
    match node.kind.as_str() {
        "ifExpression" => conditions + bodies().next().map_or(1, paths) + bodies().nth(1).map_or(1, paths),
        "forExpression" | "whileExpression" | "doWhileExpression" => conditions + bodies().next().map_or(1, paths) + 1,
        "whenExpression" => {
            let entries: Vec<&SyntaxNode> = node.children.iter().filter(|c| c.kind == "whenEntry").collect();
            let total: u64 = entries.iter().map(|entry| entry.children.iter().filter(|c| c.kind == "controlStructureBody").map(paths).sum::<u64>()).sum();
            let exhaustive = entries.iter().any(|entry| entry.children.iter().any(|c| text(c) == "else"));
            conditions + total + u64::from(!exhaustive)
        }
        "tryExpression" => {
            let body = child(node, "block").map_or(1, paths);
            body + node.children.iter().filter(|c| c.kind == "catchBlock").map(paths).sum::<u64>()
        }
        // The members of an anonymous object or a local declaration run on their own, not in this path.
        "functionLiteral" | "objectLiteral" | "functionDeclaration" | "classDeclaration" | "objectDeclaration" => 1,
        _ => node.children.iter().fold(1, |total, part| product(total, paths(part))),
    }
}

/// A function whose body has more than `max` acyclic paths.
#[must_use]
pub fn n_path_complexity(root: &SyntaxNode, options: &Options) -> Vec<RuleMatch> {
    visits(root, &|kind| kind == "functionDeclaration")
        .into_iter()
        .filter_map(|visit| {
            let count = child(visit.node, "functionBody").map_or(1, paths);
            (count > u64::try_from(options.max).unwrap_or(u64::MAX)).then(|| RuleMatch::at(visit.node.span, options.say(&count.to_string())))
        })
        .collect()
}
