//! Checks of calls whose result is the receiver itself or is dropped though the call is pure.
use crate::domain::checks::calls::call_match::{CallContext, Criteria, Exempt, finder};
use crate::domain::checks::jnodes::kids;
use crate::domain::checks::jsyntax::{class_members, method_of, name_of, parameter_count};
use crate::domain::checks::finder_checks::TypedFind;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::LazyLock;
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_api::domain::types::UnitTypeFacts;
use ward_analysis_engine::domain::check::{text, visits};
use ward_analysis_engine::domain::regex::Builtin;

const JODA: &str = "org.joda.time.";
const CONVERSIONS: [(&str, &str); 5] = [
    ("DateTime", "toDateTime"),
    ("Duration", "toDuration"),
    ("Instant", "toInstant"),
    ("Interval", "toInterval"),
    ("Period", "toPeriod"),
];

fn regex(source: &str) -> Builtin {
    Builtin::new(source)
}

fn conversion(type_name: &str, method: &str) -> Criteria {
    Criteria {
        declaring_types: BTreeSet::from([format!("{JODA}{type_name}")]),
        names: BTreeSet::from([method.to_owned()]),
        receiver_types: BTreeSet::new(),
        receiver_array: false,
        text: regex("\\(\\)$"),
        spaced_text: regex(""),
        ignored: false,
        argument_types: BTreeSet::new(),
        any_argument_types: BTreeSet::new(),
        argument_primitive_array: false,
        not_on_library_result: BTreeSet::new(),
        exempt: Exempt::Nothing,
    }
}

/// A Joda conversion with no argument, which returns its receiver.
pub fn joda_to_self() -> TypedFind {
    let finders: Vec<TypedFind> = CONVERSIONS
        .iter()
        .map(|(type_name, method)| finder(conversion(type_name, method), CallContext::default()))
        .collect();
    Box::new(move |root, types| {
        finders
            .iter()
            .flat_map(|find| find(root, types))
            .collect()
    })
}

/// The calls `jdk_calls` finds, plus a statement that calls a record accessor or a plain getter
/// of a class declared in the file and drops the result.
pub fn ignored_pure_call(jdk_calls: TypedFind) -> TypedFind {
    Box::new(move |root, types| {
        let pure = pure_accessors(root);
        let mut spans = jdk_calls(root, types);
        spans.extend(
            visits(root, &|kind| kind == "statement")
                .into_iter()
                .map(|visit| visit.node)
                .filter(|statement| drops_accessor(statement, types, &pure))
                .map(|statement| statement.span),
        );
        spans
    })
}

fn pure_accessors(root: &SyntaxNode) -> BTreeMap<String, BTreeSet<String>> {
    let mut pure: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for record in visits(root, &|kind| kind == "recordDeclaration") {
        pure.entry(name_of(record.node))
            .or_insert_with(|| record_accessors(record.node));
    }
    for class in visits(root, &|kind| kind == "classDeclaration") {
        pure.entry(name_of(class.node))
            .or_insert_with(|| getters(class.node));
    }
    pure
}

fn record_accessors(record: &SyntaxNode) -> BTreeSet<String> {
    let all = crate::domain::checks::finder_checks::all_descendants(record);
    let mut names: BTreeSet<String> = all
        .iter()
        .filter(|node| node.kind == "recordComponent")
        .map(|node| {
            kids(node, "identifier")
                .last()
                .map(|id| text(id))
                .unwrap_or_default()
        })
        .collect();
    for method in all.iter().filter(|node| node.kind == "methodDeclaration") {
        names.remove(&name_of(method));
    }
    names
}

/// The end of a method that only returns a name.
static FIELD_GETTER: LazyLock<Builtin> = LazyLock::new(|| regex("\\{return(this\\.)?\\w+;\\}$"));

fn getters(class: &SyntaxNode) -> BTreeSet<String> {
    let methods: Vec<&SyntaxNode> = kids(class, "classBody")
        .into_iter()
        .flat_map(class_members)
        .filter_map(method_of)
        .collect();
    methods
        .iter()
        .filter(|method| parameter_count(method) == 0)
        .filter(|method| FIELD_GETTER.is_match(&text(method)))
        .map(|method| name_of(method))
        .filter(|name| methods.iter().filter(|m| name_of(m) == *name).count() == 1)
        .collect()
}

fn drops_accessor(
    statement: &SyntaxNode,
    types: &UnitTypeFacts,
    pure: &BTreeMap<String, BTreeSet<String>>,
) -> bool {
    let [call, _] = statement.children.as_slice() else {
        return false;
    };
    call.kind == "expression"
        && types.call_target(&call.span).is_some_and(|target| {
            target.parameters.is_empty()
                && !target.is_static
                && target.declaring_type.as_ref().is_some_and(|owner| {
                    let simple = owner.name.rsplit('.').next().unwrap_or(&owner.name);
                    pure.get(simple).is_some_and(|names| names.contains(&target.name))
                })
        })
}
