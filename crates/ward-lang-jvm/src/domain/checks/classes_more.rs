//! Java checks on test classes, regex literals, boxed locks and static assignments.
use crate::domain::tree_shapes::ASSIGNMENT_PARTS;
use super::jnodes::{field_names, kid, members_of, name, simple_name};
use crate::domain::checks::strings::literal_argument::{compiles, literal_flag};
use super::members;
use super::finder_checks::{FindBoxed, Hit, TypedFind, all_descendants};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::LazyLock;
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_api::domain::types::FactKind;
use ward_analysis_engine::domain::rule::FactNeed;
use ward_analysis_engine::domain::check::{text, visits};
use ward_analysis_engine::domain::regex::Builtin;

/// The regular expression groups of the call: the delimiter after the literal and the rest of the call.
const DELIMITER_GROUP: usize = 3;
const REST_GROUP: usize = 4;
/// The groups of the `equals` pattern that hold the receiver and the argument of `receiver.equals(argument)`.
const RECEIVER_GROUP: usize = 3;
const ARGUMENT_GROUP: usize = 4;

const CLASS: &str = "classDeclaration";

fn pattern(source: &str) -> Builtin {
    Builtin::new(source)
}

fn is_test_annotation(annotation: &str) -> bool {
    let bare = annotation.split('(').next().unwrap_or(annotation);
    let bare = bare.strip_prefix('@').unwrap_or(bare);
    matches!(
        simple_name(bare),
        "Test" | "ParameterizedTest" | "RepeatedTest" | "TestFactory" | "TestTemplate"
    )
}

fn written_modifiers(holder: &SyntaxNode) -> Vec<String> {
    holder
        .children
        .iter()
        .filter(|c| matches!(c.kind.as_str(), "modifier" | "classOrInterfaceModifier"))
        .map(text)
        .collect()
}

/// A package-private void method with no parameters in a test class that has no test annotation.
pub fn detached_test_case() -> FindBoxed {
    Box::new(|root, _| {
        visits(root, &|k| k == CLASS)
            .into_iter()
            .map(|v| members_of(v.node))
            .filter(|all| {
                all.iter().any(|m| {
                    written_modifiers(m.holder)
                        .iter()
                        .any(|w| w.starts_with('@') && is_test_annotation(w))
                })
            })
            .flatten()
            .filter(|m| {
                let modifiers = written_modifiers(m.holder);
                m.node.kind == members::METHOD
                    && !modifiers.iter().any(|w| {
                        w.starts_with('@')
                            || matches!(w.as_str(), "private" | "protected" | "static")
                    })
                    && kid(m.node, "typeTypeOrVoid").map(text).as_deref() == Some("void")
                    && all_descendants(m.node)
                        .iter()
                        .all(|n| n.kind != "formalParameter")
            })
            .map(|m| Hit::at(m.node.span))
            .collect()
    })
}

fn unescape(quoted: &str) -> String {
    let body = &quoted[1..quoted.len() - 1];
    let mut out = String::new();
    let mut chars = body.chars();
    while let Some(c) = chars.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        match chars.next() {
            Some('n') => out.push('\n'),
            Some('t') => out.push('\t'),
            Some(other) => out.push(other),
            None => out.push('\\'),
        }
    }
    out
}

/// What `invalid-regex-literal` reads.
#[must_use]
pub fn invalid_regex_need() -> FactNeed {
    FactNeed::of(&["expression"], &[FactKind::Call])
}

const REGEX_OWNERS: [&str; 2] = ["java.lang.String", "java.util.regex.Pattern"];

/// A call of a `String` or `Pattern` method that takes a regular expression, whose first argument
/// is a string literal that is not a valid one. A call of any other method of that name, or on a
/// receiver whose type is unknown, is not judged.
pub fn invalid_regex_literal() -> TypedFind {
    let call = pattern(
        "^(compile|matches|split|replaceAll|replaceFirst)\\((\"(?:[^\"\\\\]|\\\\.)*+\")\\s*+([,)])(.*)",
    );
    Box::new(move |root, types| {
        visits(root, &|k| k == "expression")
            .into_iter()
            .filter_map(|v| kid(v.node, "methodCall").map(|method| (v.node, method)))
            .filter(|(expression, method)| {
                types.call_target(&expression.span).is_some_and(|target| {
                    target
                        .declaring_type
                        .as_ref()
                        .is_some_and(|owner| REGEX_OWNERS.contains(&owner.name.as_str()))
                }) && call
                    .captures(&text(method))
                    .is_some_and(|found| {
                        !literal_flag(found.text(DELIMITER_GROUP), found.text(REST_GROUP))
                            && !compiles(&unescape(found.text(2)))
                    })
            })
            .map(|(_, method)| method.span)
            .collect()
    })
}

/// The first release whose `ScheduledThreadPoolExecutor` starts a worker for a task when it has
/// no core thread.
const ON_DEMAND_WORKERS: usize = 9;

/// `new ScheduledThreadPoolExecutor(0...)` in a project known to run on a release before 9, where
/// the pool never starts a worker and so never runs a task.
pub fn scheduled_pool_without_core_threads(release: usize) -> FindBoxed {
    let creation = pattern(r"^new\s*(java\.util\.concurrent\.)?ScheduledThreadPoolExecutor\(\s*0\s*[,)]");
    Box::new(move |root, _| {
        if release == 0 || release >= ON_DEMAND_WORKERS {
            return Vec::new();
        }
        visits(root, &|k| k == "expression")
            .into_iter()
            .filter(|v| creation.is_match(&text(v.node)))
            .map(|v| Hit::at(v.node.span))
            .collect()
    })
}

/// The creation of a boxed primitive.
static NEW_BOXED: LazyLock<Builtin> = LazyLock::new(|| {
    pattern(
        "^new(?:java\\.lang\\.)?(?:Integer|Long|Short|Byte|Character|Float|Double|Boolean)\\(",
    )
});

fn boxed_fields(class: &SyntaxNode) -> BTreeSet<String> {
    members_of(class)
        .into_iter()
        .filter(|m| m.node.kind == members::FIELD)
        .flat_map(|m| all_descendants(m.holder))
        .filter(|n| n.kind == "variableDeclarator" && n.children.len() == ASSIGNMENT_PARTS)
        .filter(|n| NEW_BOXED.is_match(&text(&n.children[2])))
        .map(|n| text(&n.children[0]))
        .collect()
}

/// A `synchronized` block whose lock is a boxed primitive created with `new`.
pub fn unshared_boxed_lock() -> FindBoxed {
    Box::new(|root, _| {
        visits(root, &|k| k == CLASS)
            .into_iter()
            .flat_map(|v| {
                let fields = boxed_fields(v.node);
                if fields.is_empty() {
                    return Vec::new();
                }
                all_descendants(v.node)
                    .into_iter()
                    .filter(|n| {
                        n.kind == "statement"
                            && n.children.len() > 2
                            && n.children[0].kind == "'synchronized'"
                    })
                    .filter(|n| {
                        let lock = text(&n.children[2]);
                        fields.contains(lock.strip_prefix("this.").unwrap_or(&lock))
                    })
                    .map(|n| Hit::at(n.span))
                    .collect()
            })
            .collect()
    })
}

/// An assignment in a constructor to a static field that is not final.
pub fn assignment_to_non_final_static() -> FindBoxed {
    let target = pattern("^(?:(\\w+)\\.)?(\\w+)(?:[-+*/%&|^]|<<|>>>?)?=(?!=)");
    Box::new(move |root, _| {
        visits(root, &|k| k == CLASS)
            .into_iter()
            .flat_map(|v| {
                let all = members_of(v.node);
                let statics: BTreeSet<String> = all
                    .iter()
                    .filter(|m| m.node.kind == members::FIELD)
                    .filter(|m| {
                        let modifiers = written_modifiers(m.holder);
                        modifiers.iter().any(|w| w == "static")
                            && !modifiers.iter().any(|w| w == "final")
                    })
                    .flat_map(|m| field_names(m.node))
                    .collect();
                let class_name = name(v.node);
                all.iter()
                    .filter(|m| m.node.kind == members::CONSTRUCTOR)
                    .flat_map(|m| visits(m.node, &|k| k == "expression"))
                    .filter_map(|visit| {
                        let found = target.captures(&text(visit.node))?;
                        let field = found.text(2).to_owned();
                        let qualifier = found.text(1);
                        (statics.contains(&field)
                            && (qualifier.is_empty() || qualifier == class_name))
                            .then(|| Hit::with(visit.node.span, field))
                    })
                    .collect::<Vec<_>>()
            })
            .collect()
    })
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
