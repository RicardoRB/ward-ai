//! Checks of casts, class tests and what proves the type of a value.
pub mod cast_checks;
pub(crate) mod cast_classes;
pub(crate) mod cast_conditions;
pub(crate) mod cast_proofs;
pub(crate) mod held_types;
pub mod impossible_conversion;
pub mod instance_checks;
pub(crate) mod known_conditions;
pub mod listed_casts;
pub mod record_pattern_types;
pub mod redundant_instanceof;
pub(crate) mod returned_types;
pub mod type_state;
