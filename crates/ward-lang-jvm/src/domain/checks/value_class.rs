//! `value-class-identity`: code that relies on the identity of a value-based class, such as a lock
//! on an `Integer`, `System.identityHashCode` of an `Optional` or a weak-keyed cache of one.
use super::call_match::call_arguments;
use super::support::{TypedFind, all_descendants};
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_api::domain::types::{CallTarget, FactKind, TypeRef, UnitTypeFacts};
use ward_analysis_engine::domain::check::{text, visits};
use ward_analysis_engine::domain::rule::FactNeed;

const EXPRESSION: &str = "expression";
const STATEMENT: &str = "statement";

const NAMES: [&str; 32] = [
    "java.lang.Boolean",
    "java.lang.Byte",
    "java.lang.Character",
    "java.lang.Double",
    "java.lang.Float",
    "java.lang.Integer",
    "java.lang.Long",
    "java.lang.Short",
    "java.lang.ProcessHandle",
    "java.lang.Runtime.Version",
    "java.time.Duration",
    "java.time.Instant",
    "java.time.LocalDate",
    "java.time.LocalDateTime",
    "java.time.LocalTime",
    "java.time.MonthDay",
    "java.time.OffsetDateTime",
    "java.time.OffsetTime",
    "java.time.Period",
    "java.time.Year",
    "java.time.YearMonth",
    "java.time.ZoneId",
    "java.time.ZoneOffset",
    "java.time.ZonedDateTime",
    "java.time.chrono.HijrahDate",
    "java.time.chrono.JapaneseDate",
    "java.time.chrono.MinguoDate",
    "java.time.chrono.ThaiBuddhistDate",
    "java.util.Optional",
    "java.util.OptionalDouble",
    "java.util.OptionalInt",
    "java.util.OptionalLong",
];
const REFERENCES: [&str; 4] = [
    "java.lang.ref.WeakReference",
    "java.lang.ref.SoftReference",
    "java.lang.ref.PhantomReference",
    "java.util.WeakHashMap",
];
const BUILDERS: [&str; 2] = [
    "com.google.common.cache.CacheBuilder",
    "com.github.benmanes.caffeine.cache.Caffeine",
];

fn is_value(ty: &TypeRef) -> bool {
    ty.array_depth == 0 && !ty.primitive && NAMES.contains(&ty.name.as_str())
}

/// What `value-class-identity` reads.
#[must_use]
pub fn need() -> FactNeed {
    FactNeed::of(&[EXPRESSION, STATEMENT], &[FactKind::Type, FactKind::Call])
}

/// The finder of `value-class-identity`.
pub fn value_class_identity() -> TypedFind {
    Box::new(|root, types| {
        visits(root, &|kind| kind == EXPRESSION || kind == STATEMENT)
            .into_iter()
            .filter(|visit| relies(visit.node, types))
            .map(|visit| visit.node.span)
            .collect()
    })
}

fn relies(node: &SyntaxNode, types: &UnitTypeFacts) -> bool {
    if node.kind == STATEMENT {
        return synchronized_on(node, types);
    }
    if node.children.len() == 2 && text(&node.children[0]) == "new" {
        return types.type_of(&node.span).is_some_and(identity_keyed);
    }
    types
        .call_target(&node.span)
        .is_some_and(|target| call(node, target, types))
}

fn synchronized_on(statement: &SyntaxNode, types: &UnitTypeFacts) -> bool {
    statement
        .children
        .first()
        .is_some_and(|first| text(first) == "synchronized")
        && all_descendants(statement)
        .into_iter()
        .find(|inner| inner.kind == EXPRESSION)
        .and_then(|lock| types.type_of(&lock.span))
        .is_some_and(is_value)
}

fn identity_keyed(ty: &TypeRef) -> bool {
    let Some(first) = ty.arguments.first() else {
        return false;
    };
    if REFERENCES.contains(&ty.name.as_str()) {
        return is_value(first);
    }
    ty.name == "java.util.IdentityHashMap"
        && (is_value(first)
            || ty
            .arguments
            .get(1)
            .is_some_and(|v| is_value(v) && v.name != "java.lang.Boolean"))
}

fn call(node: &SyntaxNode, target: &CallTarget, types: &UnitTypeFacts) -> bool {
    let Some(owner) = target.declaring_type.as_ref().map(|t| t.name.as_str()) else {
        return false;
    };
    let value = |expression: Option<&SyntaxNode>| {
        expression
            .and_then(|e| types.type_of(&e.span))
            .is_some_and(is_value)
    };
    if owner == "java.lang.System" && target.name == "identityHashCode" {
        return value(call_arguments(node).first().copied());
    }
    if owner == "java.lang.Object" && matches!(target.name.as_str(), "wait" | "notify" | "notifyAll")
    {
        return value(receiver(node));
    }
    cache(node, owner, &target.name, types)
}

fn receiver(call: &SyntaxNode) -> Option<&SyntaxNode> {
    match call.children.as_slice() {
        [receiver, dot, _] if text(dot) == "." => Some(receiver),
        _ => None,
    }
}

fn cache(node: &SyntaxNode, owner: &str, method: &str, types: &UnitTypeFacts) -> bool {
    let builds = (BUILDERS.contains(&owner) && matches!(method, "build" | "buildAsync"))
        || (owner == "com.google.common.collect.MapMaker" && method == "makeMap");
    let Some(arguments) = types
        .type_of(&node.span)
        .map(|t| &t.arguments)
        .filter(|a| a.len() >= 2)
    else {
        return false;
    };
    if !builds {
        return false;
    }
    let chain = chain(node);
    (chain.iter().any(|n| n == "weakKeys") && is_value(&arguments[0]))
        || (chain.iter().any(|n| n == "weakValues" || n == "softValues") && is_value(&arguments[1]))
}

fn chain(call: &SyntaxNode) -> Vec<String> {
    let mut names = Vec::new();
    let mut current = Some(call);
    while let Some(node) = current {
        if let [_, dot, invoked] = node.children.as_slice()
            && text(dot) == "."
        {
            names.push(method_name(invoked));
        }
        current = receiver(node);
    }
    names
}

fn method_name(invoked: &SyntaxNode) -> String {
    invoked
        .children
        .iter()
        .find(|c| c.kind == "identifier")
        .map(text)
        .unwrap_or_default()
}
