//! The checks on types, impls and modules.
use super::factories::{lint, lint_by_path};
use crate::domain::lints::{derives, impls, module_files, modules, struct_update, structs};
use ward_analysis_engine::application::rule::{CheckFactory};

pub(super) fn checks() -> Vec<(String, CheckFactory)> {
    vec![
        ("rust-multiple-inherent-impl".to_owned(), lint(impls::multiple_inherent)),
        ("rust-duplicate-mod".to_owned(), lint(modules::duplicate_mod)),
        ("rust-copy-iterator".to_owned(), lint(derives::copy_iterator)),
        ("rust-unsafe-derive-deserialize".to_owned(), lint(derives::unsafe_derive_deserialize)),
        ("rust-inconsistent-struct-constructor".to_owned(), lint(structs::inconsistent_struct_constructor)),
        ("rust-default-constructed-unit-structs".to_owned(), lint(structs::default_constructed_unit_structs)),
        ("rust-non-send-fields-in-send-ty".to_owned(), lint(structs::non_send_fields_in_send_ty)),
        ("rust-misnamed-getters".to_owned(), lint(structs::misnamed_getters)),
        ("rust-struct-field-names".to_owned(), lint(structs::struct_field_names)),
        ("rust-enum-variant-names".to_owned(), lint(structs::enum_variant_names)),
        ("rust-module-name-repetitions".to_owned(), lint(structs::module_name_repetitions)),
        ("rust-derived-hash-with-manual-eq".to_owned(), lint(derives::derived_hash_with_manual_eq)),
        ("rust-derive-ord-xor-partial-ord".to_owned(), lint(derives::derive_ord_xor_partial_ord)),
        ("rust-expl-impl-clone-on-copy".to_owned(), lint(derives::expl_impl_clone_on_copy)),
        ("rust-non-canonical-clone-impl".to_owned(), lint(derives::non_canonical_clone_impl)),
        ("rust-non-canonical-partial-ord-impl".to_owned(), lint(derives::non_canonical_partial_ord_impl)),
        ("rust-new-without-default".to_owned(), lint(derives::new_without_default)),
        ("rust-self-named-constructors".to_owned(), lint(derives::self_named_constructors)),
        ("rust-new-ret-no-self".to_owned(), lint(derives::new_ret_no_self)),
        ("rust-return-self-not-must-use".to_owned(), lint(derives::return_self_not_must_use)),
        ("rust-needless-update".to_owned(), lint(struct_update::needless_update)),
        ("rust-missing-fields-in-debug".to_owned(), lint(struct_update::missing_fields_in_debug)),
        ("rust-mod-module-files".to_owned(), lint_by_path(module_files::mod_module_files)),
        ("rust-self-named-module-files".to_owned(), lint_by_path(module_files::self_named_module_files)),
        ("rust-definition-in-module-root".to_owned(), lint_by_path(module_files::definition_in_module_root)),
    ]
}
