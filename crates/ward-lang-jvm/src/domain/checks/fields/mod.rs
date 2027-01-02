//! Checks of fields: what writes them, reads them and hands them out.
pub mod constructor_static_writes;
pub mod ejb_statics;
pub mod explicit_initialization;
pub mod exposed_state;
pub mod field_checks;
pub mod field_design;
pub mod hidden_field;
pub mod internal_arrays;
pub mod loggers;
pub mod redundant_this;
pub mod replaced_field;
pub mod require_this;
pub mod sealed_field_use;
pub mod static_assignment;
pub mod static_writes;
pub mod stored_arrays;
pub mod unwritten_public_field;
