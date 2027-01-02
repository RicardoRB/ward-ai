//! The finders that read how a collection is handled: a cast to a mutable type, a long chain of
//! operations that builds a collection at each step, and a call that passes many values unnamed.
use super::callee::{Args, Signature};
use super::visibility::{Callee, File};
use super::{Options, child, declared, has_modifier, operand};
use crate::domain::checks::finder_checks::{Hit, TypedHitCheck, TypedHitFind};
use std::collections::BTreeSet;
use ward_analysis_api::domain::ir::{Certainty, Span, SyntaxNode};
use ward_analysis_api::domain::types::FactKind;
use ward_analysis_engine::domain::check::{text, visits};
use ward_analysis_engine::domain::rule::{FactNeed, RuleMatch};

const POSTFIX: &str = "postfixUnaryExpression";
const OPERATION: &str = "postfixUnaryOperation";
const MUTABLE: [&str; 5] = ["MutableList", "MutableSet", "MutableMap", "MutableCollection", "MutableIterable"];
const READ_ONLY: [&str; 6] = ["List", "Set", "Map", "Collection", "Iterable", "Iterator"];
/// The functions that give a read-only collection.
const READ_ONLY_FACTORIES: [&str; 9] =
    ["listOf", "setOf", "mapOf", "emptyList", "emptySet", "emptyMap", "listOfNotNull", "sequenceOf", "toList"];
/// The functions that give a collection, or a sequence to a chain that starts with them.
const COLLECTION_FACTORIES: [&str; 8] =
    ["listOf", "setOf", "mapOf", "mutableListOf", "mutableSetOf", "arrayListOf", "emptyList", "listOfNotNull"];
/// The operations of a collection that return a new collection at each step.
const STEPS: [&str; 22] = [
    "map", "mapNotNull", "mapIndexed", "filter", "filterNot", "filterNotNull", "filterIsInstance", "filterIndexed",
    "flatMap", "take", "drop", "takeWhile", "dropWhile", "distinct", "distinctBy", "sorted", "sortedBy",
    "sortedDescending", "withIndex", "zip", "onEach", "reversed",
];

/// The name of the first simple user type of a type node, as `List` in `List<Int>?`.
pub(super) fn type_name(node: &SyntaxNode) -> Option<String> {
    if node.kind == "simpleUserType" {
        return child(node, "simpleIdentifier").map(text);
    }
    node.children.iter().find_map(type_name)
}

/// The type written for `name` as a parameter, property or local of the function or class around
/// `ancestors`, if any of them declares it.
pub(super) fn written_type(name: &str, ancestors: &[&SyntaxNode]) -> Option<String> {
    ancestors.iter().rev().filter(|a| matches!(a.kind.as_str(), "functionDeclaration" | "classDeclaration")).find_map(|scope| {
        let wanted = |kind: &str| matches!(kind, "parameter" | "variableDeclaration" | "classParameter");
        visits(scope, &wanted).into_iter().find_map(|visit| {
            let declared = child(visit.node, "simpleIdentifier").map(text)?;
            (declared == name).then(|| child(visit.node, "type").and_then(type_name)).flatten()
        })
    })
}

/// The call of a function at the head of `postfix`, as `listOf` in `listOf(1)`.
fn head_call(postfix: &SyntaxNode) -> Option<String> {
    let [head, operation, ..] = postfix.children.as_slice() else { return None };
    let name = operand(head);
    (name.kind == "simpleIdentifier" && operation.kind == OPERATION && child(operation, "callSuffix").is_some())
        .then(|| text(name))
}

/// Whether the receiver of a cast is known to be a read-only collection.
fn read_only(receiver: &SyntaxNode, ancestors: &[&SyntaxNode]) -> bool {
    let receiver = operand(receiver);
    if let Some(call) = head_call(receiver) {
        return READ_ONLY_FACTORIES.contains(&call.as_str());
    }
    receiver.kind == "simpleIdentifier"
        && written_type(&text(receiver), ancestors).is_some_and(|ty| READ_ONLY.contains(&ty.as_str()))
}

/// The types of the standard libraries that declare an `operator fun get`; each name is also the
/// call of its constructor.
const INDEXABLE: [&str; 21] = [
    "List", "MutableList", "ArrayList", "LinkedList", "Map", "MutableMap", "HashMap", "LinkedHashMap", "TreeMap",
    "ConcurrentHashMap", "Array", "ByteArray", "ShortArray", "IntArray", "LongArray", "CharArray", "FloatArray",
    "DoubleArray", "BooleanArray", "String", "CharSequence",
];
/// The functions that give an indexable value.
const INDEXABLE_FACTORIES: [&str; 10] = [
    "listOf", "mutableListOf", "arrayListOf", "mapOf", "mutableMapOf", "hashMapOf", "linkedMapOf", "arrayOf",
    "emptyList", "emptyMap",
];

/// Whether the call `name(..)` gives a value with an index operator.
fn gives_indexable(name: &str, own: &BTreeSet<String>) -> bool {
    INDEXABLE_FACTORIES.contains(&name) || INDEXABLE.contains(&name) || own.contains(name)
}

/// The classes of the file that declare an `operator fun get`.
fn classes_with_get(root: &SyntaxNode) -> BTreeSet<String> {
    let is_get = |node: &SyntaxNode| has_modifier(node, "operator") && child(node, "identifier").is_some_and(|n| text(n) == "get");
    visits(root, &|kind| kind == "classDeclaration")
        .into_iter()
        .filter(|class| visits(class.node, &|kind| kind == "functionDeclaration").iter().any(|f| is_get(f.node)))
        .filter_map(|class| child(class.node, "simpleIdentifier").map(text))
        .collect()
}

/// Whether a property of the file called `name` is initialized with an indexable value.
fn initialized_indexable(root: &SyntaxNode, name: &str, own: &BTreeSet<String>) -> bool {
    visits(root, &|kind| kind == "propertyDeclaration").into_iter().any(|visit| {
        let declared = child(visit.node, "variableDeclaration").and_then(|v| child(v, "simpleIdentifier"));
        declared.is_some_and(|d| text(d) == name)
            && child(visit.node, "expression")
                .and_then(|value| head_call(operand(value)))
                .is_some_and(|call| gives_indexable(&call, own))
    })
}

/// The receiver and the `get` call of `postfix`, when it calls `get` with one unnamed argument.
fn get_call(postfix: &SyntaxNode) -> Option<&[SyntaxNode]> {
    postfix.children.iter().enumerate().skip(1).find_map(|(at, operation)| {
        let [dot, call] = operation.children.as_slice() else { return None };
        let [name, suffix, ..] = call.children.as_slice() else { return None };
        let arguments = visits(suffix, &|kind| kind == "valueArguments");
        let arguments = arguments.first()?.node;
        let mut values = arguments.children.iter().filter(|c| c.kind == "valueArgument");
        let value = values.next()?;
        (text(dot) == "." && text(name) == "get" && values.next().is_none() && value.children.len() == 1)
            .then(|| &postfix.children[..at])
    })
}

/// A call of `get` that the index operator can replace: the receiver is a constructor or factory
/// call of an indexable type, or a name that the file declares with such a type. A receiver of an
/// unknown type is not reported, as its `get` may be no operator. Only a factory call is certain.
#[must_use]
pub fn explicit_element_access(root: &SyntaxNode, options: &Options) -> Vec<RuleMatch> {
    let own = classes_with_get(root);
    visits(root, &|kind| kind == POSTFIX)
        .into_iter()
        .filter_map(|visit| {
            let receiver = get_call(visit.node)?;
            let certainty = match receiver {
                [head, call] => {
                    let name = text(operand(head));
                    (child(call, "callSuffix").is_some() && gives_indexable(&name, &own)).then_some(())?;
                    if INDEXABLE_FACTORIES.contains(&name.as_str()) { Certainty::High } else { Certainty::Low }
                }
                [head] => {
                    let name = text(operand(head));
                    let typed = written_type(&name, &visit.ancestors)
                        .is_some_and(|ty| INDEXABLE.contains(&ty.as_str()) || own.contains(&ty));
                    (typed || initialized_indexable(root, &name, &own)).then_some(Certainty::Low)?
                }
                _ => return None,
            };
            Some(RuleMatch::at(visit.node.span, options.say("")).with_certainty(certainty))
        })
        .collect()
}

/// A cast, `as` or `as?`, to a mutable collection type. It is certain when the operand is known to
/// be a read-only collection, as a call of `listOf` or a name declared `List`; a cast of an unknown
/// value, as one of type `Any`, is a legitimate unchecked cast and is low.
#[must_use]
pub fn dont_downcast_collection_types(root: &SyntaxNode, options: &Options) -> Vec<RuleMatch> {
    let own = declared(root, &["classDeclaration", "typeAlias", "objectDeclaration"]);
    visits(root, &|kind| kind == "typeRHS")
        .into_iter()
        .filter_map(|visit| {
            let [operand, operator, target] = visit.node.children.as_slice() else { return None };
            if operator.kind != "typeOperation" || !matches!(text(operator).as_str(), "as" | "as?") {
                return None;
            }
            let wanted = type_name(target).filter(|name| MUTABLE.contains(&name.as_str()) && !own.contains(name))?;
            let certainty = if read_only(operand, &visit.ancestors) { Certainty::High } else { Certainty::Low };
            Some(RuleMatch::at(visit.node.span, options.say(&wanted)).with_certainty(certainty))
        })
        .collect()
}

/// The calls of one chain, in order, as the names of the functions called: the head's own call
/// first when it is one, then each member that is called.
fn calls_of(top: &SyntaxNode) -> Vec<String> {
    let mut names = Vec::new();
    let mut node = top;
    loop {
        let name = node.children.first().map(operand).filter(|h| h.kind == "simpleIdentifier").map(text).unwrap_or_default();
        let operations = || node.children.iter().filter(|c| c.kind == OPERATION);
        if operations().any(|op| child(op, "callSuffix").is_some()) {
            names.push(name);
        }
        let next = operations().find_map(|op| {
            child(op, "memberAccessOperator").and_then(|_| child(op, POSTFIX))
        });
        match next {
            Some(next) => node = next,
            None => return names,
        }
    }
}

/// The longest run of steps that build a collection in a row.
fn longest_run(names: &[String]) -> usize {
    let mut best = 0;
    let mut run = 0;
    for name in names {
        run = if STEPS.contains(&name.as_str()) { run + 1 } else { 0 };
        best = best.max(run);
    }
    best
}

/// A chain of more than `max` operations that each build a collection, which a sequence builds
/// once. It is certain when the chain starts from a collection function such as `listOf`; any
/// other receiver may already be a sequence, so the finding is low.
#[must_use]
pub fn could_be_sequence(root: &SyntaxNode, options: &Options) -> Vec<RuleMatch> {
    visits(root, &|kind| kind == POSTFIX)
        .into_iter()
        .filter(|visit| visit.parent().is_none_or(|parent| parent.kind != OPERATION))
        .filter_map(|visit| {
            let names = calls_of(visit.node);
            let run = longest_run(&names);
            let sequenced = names.iter().any(|n| matches!(n.as_str(), "asSequence" | "sequence" | "generateSequence"));
            if run <= options.max || sequenced {
                return None;
            }
            let known = names.first().is_some_and(|first| COLLECTION_FACTORIES.contains(&first.as_str()));
            let certainty = if known { Certainty::High } else { Certainty::Low };
            Some(RuleMatch::at(visit.node.span, options.say(&run.to_string())).with_certainty(certainty))
        })
        .collect()
}

/// The fewest arguments that could be named over `candidates`, when every one of them has more
/// than `max`: candidates that would decide differently leave the call unknown.
fn over_limit(candidates: &[Signature], unnamed: usize, max: usize) -> Option<usize> {
    candidates.iter().map(|c| c.nameable(unnamed)).min().filter(|count| *count > max)
}

/// How many arguments of the call could be named, by the facts of its callee: a class compiled
/// from Kotlin carries `kotlin.Metadata`, and only its functions take named arguments.
fn by_facts(file: &File<'_>, call: &SyntaxNode, callee: &str, args: &Args, max: usize) -> Option<usize> {
    let target = file.target_of(call, callee)?;
    if target.body.declared_by_project {
        let declaring = target.declaring_type.as_ref()?;
        let found = if file.declares_class(&declaring.name) {
            file.members_of_target(target, args)
        } else {
            file.members_elsewhere(&declaring.name, &target.name, args)
        };
        return over_limit(&found, args.unnamed, max);
    }
    if !target.declaring_annotations.iter().any(|a| a == "kotlin.Metadata") {
        return None;
    }
    let fixed = target.parameters.len().saturating_sub(1);
    let count = if target.is_varargs { args.unnamed.min(fixed) } else { args.unnamed };
    (count > max).then_some(count)
}

/// The number of arguments that the call `postfix` passes without the names it could give them,
/// when it is more than `max` and the callee is known.
fn unnamed_of<'a>(file: &File<'a>, postfix: &SyntaxNode, ancestors: &[&'a SyntaxNode], max: usize) -> Option<(Span, usize)> {
    let [head, operation, ..] = postfix.children.as_slice() else { return None };
    let name = operand(head);
    let suffix = child(operation, "callSuffix")?;
    let at = child(suffix, "valueArguments")?.span;
    let args = Args::of(suffix);
    if name.kind != "simpleIdentifier" || args.unnamed <= max {
        return None;
    }
    let callee = text(name);
    let qualified = ancestors.last().filter(|parent| parent.kind == OPERATION);
    // The import of a call that the file does not declare, when it may reach a top-level function
    // of another file.
    let mut elsewhere = None;
    let declared = match qualified {
        None => match file.resolve(&callee, &args, ancestors) {
            Callee::Declared(found) => Some(found),
            Callee::Value => return None,
            Callee::Hidden => file.unshadowed(&callee, &args, ancestors),
            Callee::Imported(path) => {
                elsewhere = Some(Some(path));
                None
            }
            Callee::Free => {
                elsewhere = Some(None);
                None
            }
        },
        Some(_) => file.member_signatures(&callee, &args, ancestors),
    };
    let count = match declared {
        Some(found) => over_limit(&found, args.unnamed, max),
        None if file.target_of(postfix, &callee).is_some() => by_facts(file, postfix, &callee, &args, max),
        None => elsewhere.and_then(|imported: Option<String>| {
            over_limit(&file.top_level_elsewhere(&callee, imported.as_deref(), &args), args.unnamed, max)
        }),
    };
    count.map(|count| (at, count))
}

/// A call that passes more than `max` values that it could name. The elements of a `vararg` have
/// no name, and neither has an argument of a Java method or of a value of a function type, so a
/// call is reported only when its callee is known: from a declaration of the file, or from facts
/// that show a class compiled from Kotlin.
#[must_use]
pub fn named_arguments(max: usize, message: String) -> TypedHitCheck {
    let need = FactNeed::of(&["userType", POSTFIX, "classDeclaration", "atomicExpression"], &[FactKind::Call, FactKind::Members]);
    let find: TypedHitFind = Box::new(move |root, types| {
        let file = File::new(root, types);
        visits(root, &|kind| kind == POSTFIX)
            .into_iter()
            .filter_map(|visit| unnamed_of(&file, visit.node, &visit.ancestors, max))
            .map(|(span, count)| Hit::with(span, count.to_string()))
            .collect()
    });
    TypedHitCheck::new(message.replace("{max}", &max.to_string()), need, find)
}
