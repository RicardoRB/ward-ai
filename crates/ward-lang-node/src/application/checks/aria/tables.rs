//! The mirrored ARIA tables of Biome 2.5.15, bundled from the module's resources.
use crate::domain::checks::aria::{AriaRoleTable, TableText};
use std::sync::Arc;
use ward_analysis_engine::application::rule::BodyError;

const ROLES: &str =
    include_str!("../../../../../../ward-lang-node/src/main/resources/aria/aria-roles.tsv");
const IMPLICIT: &str = include_str!(
    "../../../../../../ward-lang-node/src/main/resources/aria/aria-implicit-roles.tsv"
);
const ATTRIBUTES: &str =
    include_str!("../../../../../../ward-lang-node/src/main/resources/aria/aria-attributes.tsv");
const HANDLERS: &str = include_str!(
    "../../../../../../ward-lang-node/src/main/resources/aria/aria-event-handlers.tsv"
);
const SEMANTIC: &str =
    include_str!("../../../../../../ward-lang-node/src/main/resources/aria/aria-role-elements.tsv");

/// The ARIA role table, parsed from the bundled text.
///
/// # Errors
/// Fails when a bundled table cannot be read, which a build with the shipped tables never does.
pub(super) fn load() -> Result<Arc<AriaRoleTable>, BodyError> {
    AriaRoleTable::parse(TableText {
        roles: ROLES,
        implicit: IMPLICIT,
        attributes: ATTRIBUTES,
        handlers: HANDLERS,
        semantic: SEMANTIC,
    })
    .map(Arc::new)
    .map_err(|error| BodyError::Invalid(format!("the ARIA tables cannot be read: {error}")))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_bundled_tables_parse() {
        let table = load().expect("the shipped tables parse");
        assert!(table.is_concrete("button"));
        assert!(table.attribute("aria-hidden").is_some());
        assert_eq!(
            table.implicit_role(
                "button",
                &crate::domain::checks::aria::table::ElementFacts::default()
            ),
            Some("button")
        );
    }
}
