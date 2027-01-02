//! Calls of methods that JDK 8 does not have.
use crate::domain::checks::finder_checks::{Hit, TypedHitFind};
use ward_analysis_api::domain::types::{FactKind, UnitTypeFacts};
use ward_analysis_engine::domain::check::visits;
use ward_analysis_engine::domain::rule::FactNeed;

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
