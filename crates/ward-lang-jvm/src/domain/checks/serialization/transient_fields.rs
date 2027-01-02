//! `transient` fields of classes that are not serializable.
use crate::domain::checks::node_readers::{field_declarations};
use crate::domain::checks::node_readers::{modifier_words};
use crate::domain::checks::node_readers::{only};
use crate::domain::checks::finder_checks::{Find, Hit};
use ward_analysis_engine::domain::check::text;

/// A class that is not serializable but declares a `transient` field.
pub const TRANSIENT_IN_PLAIN_CLASS: Find = |root, _| {
    only("classDeclaration", root)
        .into_iter()
        .filter(|class| {
            let header: Vec<String> = class
                .children
                .iter()
                .filter(|c| c.kind != "classBody")
                .map(|c| format!("{}:{}", c.kind, text(c)))
                .collect();
            let header = header.join(" ");
            !header.contains("'extends'")
                && !header.contains("Serializable")
                && !header.contains("Externalizable")
                && field_declarations(class)
                    .into_iter()
                    .any(|m| modifier_words(m).iter().any(|w| w == "transient"))
        })
        .map(|class| Hit::at(class.span))
        .collect()
};
