//! Checks on concurrent maps, JDK 8 APIs and AutoValue constructor order.
use ward_analysis_engine::domain::regex::Builtin;
use super::jnodes::{imported, kid, kids, members_of, modifiers, name, resolves};
use super::members;
use super::finder_checks::{FindBoxed, Hit, TypedHitFind, all_descendants};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::LazyLock;
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_api::domain::types::{FactKind, UnitTypeFacts};
use ward_analysis_engine::domain::check::{text, visits};
use ward_analysis_engine::domain::rule::FactNeed;

fn regex(source: &str) -> Builtin {
    Builtin::new(source)
}

// ---- concurrent-sequence ----

const MAP: &str = "ConcurrentHashMap";
const QUALIFIED: &str = "java.util.concurrent.ConcurrentHashMap";
const CONDITION: usize = 2;
const BRANCH: usize = 4;
const CALL_PARTS: usize = 3;

fn declared_maps(root: &SyntaxNode) -> BTreeSet<String> {
    let imports = imported(root);
    let mut names = BTreeSet::new();
    for node in all_descendants(root) {
        if ![
            "fieldDeclaration",
            "localVariableDeclaration",
            "formalParameter",
        ]
        .contains(&node.kind.as_str())
        {
            continue;
        }
        let written = node
            .children
            .iter()
            .find(|c| c.kind == "typeType" || c.kind == "typeTypeOrVoid")
            .map(text)
            .unwrap_or_default();
        let bare = written.split('<').next().unwrap_or_default().to_owned();
        if bare == QUALIFIED || (bare == MAP && resolves(&imports, MAP, QUALIFIED)) {
            names.extend(
                all_descendants(node)
                    .into_iter()
                    .filter(|id| id.kind == "variableDeclaratorId")
                    .map(text),
            );
        }
    }
    names
}

fn map_test(maps: &BTreeSet<String>) -> Builtin {
    let quoted: Vec<String> = maps.iter().map(|m| format!("\\Q{m}\\E")).collect();
    let map = format!("(?:this\\.)?(?:{})", quoted.join("|"));
    regex(&format!(
        "^!?{map}\\.containsKey\\(.*\\)$|^{map}\\.get\\(.*\\)(?:==|!=)null$|^null(?:==|!=){map}\\.get\\(.*\\)$"
    ))
}

fn is_put_on(node: &SyntaxNode, maps: &BTreeSet<String>) -> bool {
    let parts = &node.children;
    node.kind == "expression"
        && parts.len() == CALL_PARTS
        && parts[1].kind == "'.'"
        && parts[2].kind == "methodCall"
        && kid(&parts[2], "identifier").is_some_and(|id| text(id) == "put")
        && maps.contains(
            text(&parts[0])
                .strip_prefix("this.")
                .unwrap_or(&text(&parts[0])),
        )
}

/// A `put` inside the branch of a test of the same concurrent map.
pub fn concurrent_sequence() -> FindBoxed {
    Box::new(|root, _| {
        let maps = declared_maps(root);
        if maps.is_empty() {
            return Vec::new();
        }
        let test = map_test(&maps);
        visits(root, &|k| k == "statement")
            .into_iter()
            .filter_map(|visit| {
                let parts = &visit.node.children;
                if parts.len() <= BRANCH
                    || parts[0].kind != "'if'"
                    || !test.is_whole_match(&text(&parts[CONDITION]))
                {
                    return None;
                }
                all_descendants(&parts[BRANCH])
                    .into_iter()
                    .find(|n| is_put_on(n, &maps))
                    .map(|n| Hit::at(n.children[2].span))
            })
            .collect()
    })
}

// ---- jdk8-api ----

const ADDED: [(&str, &[&str]); 10] = [
    ("java.util.List", &["of", "copyOf"]),
    ("java.util.Set", &["of", "copyOf"]),
    ("java.util.Map", &["of", "ofEntries", "entry", "copyOf"]),
    (
        "java.util.Optional",
        &["isEmpty", "ifPresentOrElse", "or", "stream", "orElseThrow"],
    ),
    (
        "java.lang.String",
        &[
            "isBlank",
            "strip",
            "stripLeading",
            "stripTrailing",
            "lines",
            "repeat",
        ],
    ),
    (
        "java.util.Objects",
        &["requireNonNullElse", "requireNonNullElseGet"],
    ),
    ("java.nio.file.Files", &["readString", "writeString"]),
    (
        "java.io.InputStream",
        &["readAllBytes", "readNBytes", "transferTo"],
    ),
    (
        "java.util.stream.Stream",
        &["takeWhile", "dropWhile", "ofNullable", "toList"],
    ),
    (
        "java.util.stream.Collectors",
        &[
            "toUnmodifiableList",
            "toUnmodifiableSet",
            "toUnmodifiableMap",
            "filtering",
            "flatMapping",
        ],
    ),
];
const RELEASE: i64 = 8;

/// What `jdk8-api` reads.
#[must_use]
pub fn jdk8_need() -> FactNeed {
    FactNeed::of(&["expression"], &[FactKind::Call])
}

/// A call of a method that JDK 8 does not have.
pub fn jdk8_api(release: i64) -> TypedHitFind {
    Box::new(move |root, types: &UnitTypeFacts| {
        if release != RELEASE {
            return Vec::new();
        }
        visits(root, &|k| k == "expression")
            .into_iter()
            .filter_map(|visit| {
                let target = types.call_target(&visit.node.span)?;
                let owner = target.declaring_type.as_ref()?.name.clone();
                ADDED
                    .iter()
                    .any(|(class, methods)| {
                        *class == owner && methods.contains(&target.name.as_str())
                    })
                    .then(|| Hit::with(visit.node.span, format!("{owner}.{}", target.name)))
            })
            .collect()
    })
}

// ---- auto-value-order ----

fn is_auto_value(annotation: &str, imports: &BTreeSet<String>) -> bool {
    annotation == "@com.google.auto.value.AutoValue"
        || (annotation == "@AutoValue"
            && resolves(imports, "AutoValue", "com.google.auto.value.AutoValue"))
}

fn has_clause(class: &SyntaxNode, keyword: &str) -> bool {
    class.children.iter().any(|c| c.kind == keyword)
}

fn accessor(member: &super::jnodes::Member<'_>) -> bool {
    let mods = super::jnodes::holder_modifiers(member.holder);
    let method = member.node;
    method.kind == members::METHOD
        && mods.iter().any(|m| m == "abstract")
        && !mods.iter().any(|m| m == "static")
        && kid(method, "formalParameters").is_none_or(|l| {
            !all_descendants(l)
                .into_iter()
                .any(|n| n.kind == "formalParameter" || n.kind == "receiverParameter")
        })
        && !["toString", "hashCode"].contains(&name(method).as_str())
        && method
            .children
            .iter()
            .find(|c| c.kind == "typeType" || c.kind == "typeTypeOrVoid")
            .is_some_and(|t| text(t) != "void")
}

fn property(accessor: &str, getter: &Builtin) -> String {
    let Some(found) = getter.captures(accessor) else {
        return accessor.to_owned();
    };
    let stem = found.text(2);
    let mut chars = stem.chars();
    let (Some(first), Some(second)) = (chars.next(), chars.next()) else {
        return stem.to_lowercase();
    };
    if second.is_uppercase() {
        stem.to_owned()
    } else {
        format!("{}{}{}", first.to_lowercase(), second, chars.as_str())
    }
}

/// The name of a getter, split after its prefix.
static GETTER: LazyLock<Builtin> = LazyLock::new(|| regex("^(get|is)([A-Z].*)$"));

fn property_names(class: &SyntaxNode) -> Vec<String> {
    let accessors: Vec<String> = members_of(class)
        .iter()
        .filter(|m| accessor(m))
        .map(|m| name(m.node))
        .collect();
    let prefixed = accessors.iter().all(|n| GETTER.is_whole_match(n));
    accessors
        .into_iter()
        .map(|n| if prefixed { property(&n, &GETTER) } else { n })
        .collect()
}

fn auto_value_properties(root: &SyntaxNode) -> BTreeMap<String, Vec<String>> {
    let imports = imported(root);
    visits(root, &|k| k == "classDeclaration")
        .into_iter()
        .filter(|visit| modifiers(visit).iter().any(|m| is_auto_value(m, &imports)))
        .filter(|visit| {
            !has_clause(visit.node, "'extends'") && !has_clause(visit.node, "'implements'")
        })
        .map(|visit| (name(visit.node), property_names(visit.node)))
        .collect()
}

/// A plain or `this.`-qualified name.
static OWN_NAME: LazyLock<Builtin> = LazyLock::new(|| regex("^(?:this\\.)?([A-Za-z_$][\\w$]*)$"));

fn argument_names(creator: &SyntaxNode) -> Vec<String> {
    let arguments = kid(creator, "classCreatorRest")
        .and_then(|rest| kid(rest, "arguments"))
        .and_then(|list| kid(list, "expressionList"))
        .map(|list| kids(list, "expression"))
        .unwrap_or_default();
    let mut names = Vec::new();
    for argument in arguments {
        let Some(found) = OWN_NAME.captures(&text(argument)) else {
            return Vec::new();
        };
        names.push(found.text(1).to_owned());
    }
    names
}

/// An `AutoValue_` constructor call whose arguments are a permutation of the properties.
pub fn auto_value_order() -> FindBoxed {
    Box::new(|root, _| {
        let properties = auto_value_properties(root);
        if properties.is_empty() {
            return Vec::new();
        }
        visits(root, &|k| k == "creator")
            .into_iter()
            .filter_map(|visit| {
                let created = kid(visit.node, "createdName").map(text).unwrap_or_default();
                let up = visit.ancestors.last()?;
                if !created.starts_with("AutoValue_") {
                    return None;
                }
                let expected = properties.get(created.rsplit('_').next().unwrap_or(""))?;
                let given = argument_names(visit.node);
                let same: BTreeSet<&String> = given.iter().collect();
                let wanted: BTreeSet<&String> = expected.iter().collect();
                let permuted =
                    given.len() == expected.len() && same == wanted && same.len() == given.len();
                (permuted && &given != expected).then(|| Hit::at(up.span))
            })
            .collect()
    })
}
