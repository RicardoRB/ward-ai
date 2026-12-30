//! The scoped checks of TypeScript and JavaScript rules: the checks that read the bindings and
//! references of a unit.
pub mod block_var;
pub mod common_js;
pub mod distance;
mod expression;
pub mod extend_native;
pub mod use_expect;
pub mod hidden_field;
pub mod imports_shadows;
pub mod jsx_key;
mod jsx_ref;
pub mod localize;
pub mod local_name;
pub mod documented;
pub mod loop_condition;
pub mod loop_function;
pub mod module_state;
pub mod names;
pub mod prefer_const;
pub mod redeclare;
pub mod restricted_globals;
pub mod focused_tests;
pub mod test_names;
pub mod support;
pub mod type_only;
pub mod use_before_define;
pub mod vue_ref;
