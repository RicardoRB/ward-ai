//! `equals` that compares one member with another.
use crate::domain::checks::jnodes::name;
use crate::domain::checks::members;
use crate::domain::checks::finder_checks::{FindBoxed, Hit};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::LazyLock;
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::{text, visits};
use ward_analysis_engine::domain::regex::Builtin;

/// The groups of the `equals` pattern that hold the receiver and the argument of `receiver.equals(argument)`.
const RECEIVER_GROUP: usize = 3;

const ARGUMENT_GROUP: usize = 4;

fn pattern(source: &str) -> Builtin {
    Builtin::new(source)
}

/// The prefix of the name of a getter.
static GETTER_PREFIX: LazyLock<Builtin> = LazyLock::new(|| pattern("^(?:get|is)(?=[A-Z])"));

fn member_of(written: &str) -> String {
    let bare = written.replace("()", "");
    let stripped = GETTER_PREFIX
        .captures(&bare)
        .map_or(bare.as_str(), |found| &bare[found.text(0).len()..]);
    let mut chars = stripped.chars();
    match chars.next() {
        None => bare.clone(),
        Some(first) => first.to_lowercase().chain(chars).collect(),
    }
}

/// The end of a method without parameters that only returns a name.
static FIELD_GETTER: LazyLock<Builtin> =
    LazyLock::new(|| pattern("\\(\\)(?:throws[\\w.,]+)?\\{return(?:this\\.)?(\\w+);\\}$"));

/// The fields that the methods without parameters of this file only return, by method name.
fn returned_fields(root: &SyntaxNode) -> BTreeMap<String, BTreeSet<String>> {
    let mut returned: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for visit in visits(root, &|k| k == members::METHOD) {
        if let Some(found) = FIELD_GETTER.captures(&text(visit.node)) {
            returned
                .entry(name(visit.node))
                .or_default()
                .insert(found.text(1).to_owned());
        }
    }
    returned
}

/// The member a text names: the field a getter of this file returns, or the name itself.
fn members_named(written: &str, returned: &BTreeMap<String, BTreeSet<String>>) -> BTreeSet<String> {
    let mut named = BTreeSet::from([member_of(written)]);
    if written.ends_with("()")
        && let Some(fields) = returned.get(&written.replace("()", ""))
    {
        named.extend(fields.iter().cloned());
    }
    named
}

/// A comparison inside `equals(Object)` of one member of this with a different member of the other.
pub fn equals_wrong_thing() -> FindBoxed {
    let pair = pattern(
        "(?:(?:java\\.util\\.)?Objects\\.equals\\(((?:this\\.)?\\w+(?:\\(\\))?),(\\w+\\.\\w+(?:\\(\\))?)\\)|((?:this\\.)?\\w+(?:\\(\\))?)\\.equals\\((\\w+\\.\\w+(?:\\(\\))?)\\))",
    );
    Box::new(move |root, _| {
        let returned = returned_fields(root);
        visits(root, &|k| k == members::METHOD)
            .into_iter()
            .map(|v| v.node)
            .filter(|m| text(m).contains("booleanequals(Object"))
            .flat_map(|m| visits(m, &|k| k == "expression"))
            .filter_map(|visit| {
                let found = pair.whole_captures(&text(visit.node))?;
                let pick = |first: usize, second: usize| {
                    if found.text(first).is_empty() {
                        found.text(second).to_owned()
                    } else {
                        found.text(first).to_owned()
                    }
                };
                let own = pick(1, RECEIVER_GROUP);
                let other = pick(2, ARGUMENT_GROUP);
                let other_name = other.split_once('.').map_or("", |(_, rest)| rest);
                let mut same = members_named(&own.replace("this.", ""), &returned);
                same.retain(|field| members_named(other_name, &returned).contains(field));
                (!other.starts_with("this.") && same.is_empty())
                    .then(|| Hit::with(visit.node.span, member_of(other_name)))
            })
            .collect()
    })
}
