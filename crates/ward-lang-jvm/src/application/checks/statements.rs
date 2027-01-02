//! The factories of the loop, parameter, condition and throws checks.
use crate::domain::checks::annotations::assisted_parameters;
use crate::domain::checks::annotations::inline_me;
use crate::domain::checks::annotations::qualifier_count;
use crate::domain::checks::annotations::reflection_queries;
use crate::domain::checks::annotations::reflective_lookups;
use crate::domain::checks::calls::auto_value_order;
use crate::domain::checks::classes::applet_constructors;
use crate::domain::checks::classes::class_shape;
use crate::domain::checks::classes::static_init_order;
use crate::domain::checks::collections::entry_set_reuse;
use crate::domain::checks::collections::null_returns;
use crate::domain::checks::collections::put_if_absent;
use crate::domain::checks::concurrency::concurrent_maps;
use crate::domain::checks::concurrency::executor_and_locks;
use crate::domain::checks::concurrency::synchronized_null_check;
use crate::domain::checks::concurrency::thread_run;
use crate::domain::checks::control_flow::control_braces;
use crate::domain::checks::control_flow::literal_conditions;
use crate::domain::checks::control_flow::loop_patterns;
use crate::domain::checks::control_flow::loop_variables;
use crate::domain::checks::declarations::early_declarations;
use crate::domain::checks::declarations::local_order;
use crate::domain::checks::declarations::overload_order;
use crate::domain::checks::declarations::parameter_shapes;
use crate::domain::checks::equality::avoid_null;
use crate::domain::checks::equality::covariant_compare_to;
use crate::domain::checks::equality::hash_code_pairs;
use crate::domain::checks::equality::mismatched_members;
use crate::domain::checks::exceptions::broad_throws;
use crate::domain::checks::exceptions::constructor_throws;
use crate::domain::checks::exceptions::exception_flow;
use crate::domain::checks::expressions::boolean_chains;
use crate::domain::checks::fields::ejb_statics;
use crate::domain::checks::fields::sealed_field_use;
use crate::domain::checks::fields::static_assignment;
use crate::domain::checks::fields::static_writes;
use crate::domain::checks::fields::stored_arrays;
use crate::domain::checks::metrics::statement_counts;
use crate::domain::checks::modifiers::required_modifiers;
use crate::domain::checks::names::named_after_class;
use crate::domain::checks::names::outer_type_filename;
use crate::domain::checks::numbers::clamps_and_masks;
use crate::domain::checks::security::security_checks;
use crate::domain::checks::strings::consecutive_appends;
use crate::domain::checks::strings::duplicated_constants;
use crate::domain::checks::tests::detached_tests;
use crate::domain::checks::tests::junit_annotations;
use crate::domain::checks::unused::class_literals;
use crate::domain::checks::unused::return_stores;
use super::typed::{Plain, built, plain, with_limit};
use crate::domain::checks::collections::arrays;
use crate::domain::checks::shapes::scoped_shape;
use crate::domain::checks::control_flow::branches;
use crate::domain::checks::collections::keyset_lookup;

use crate::domain::checks::concurrency::lazy_init_and_wait;
use crate::domain::checks::layout::curly;
use crate::domain::checks::classes::design;
use crate::domain::checks::fields::field_checks;
use crate::domain::checks::fields::field_design;

use crate::domain::checks::concurrency::guarded_by;
use crate::domain::checks::shapes::guarded_shape::{self, Forbidden, Guard};
use crate::domain::checks::fields::hidden_field;
use crate::domain::checks::classes::initialization;
use crate::domain::checks::strings::inverted_length_guard;
use crate::domain::checks::javadoc::comment_tags;
use crate::domain::checks::javadoc::javadoc_layout;
use crate::domain::checks::javadoc::inherit_doc;
use crate::domain::checks::tests::junit_serial;
use crate::domain::checks::control_flow::lazy_loops;
use crate::domain::checks::classes::lifecycle;
use crate::domain::checks::concurrency::lock_exposure;
use crate::domain::checks::security::unsafe_class;
use crate::domain::checks::concurrency::lock_scope;




use crate::domain::checks::metrics::npath;
use crate::domain::checks::numbers::magic_numbers;
use crate::domain::checks::declarations::parameters;

use crate::domain::checks::serialization::serializable_fields;
use crate::domain::checks::concurrency::shared_variable;
use crate::domain::checks::numbers::shift_of_sum;



use crate::domain::checks::concurrency::sync_accessor;
use crate::domain::checks::unused::private_members;
use crate::domain::checks::classes::accessors;

use ward_analysis_engine::application::rule::{BodyError, BuiltCheck, CheckFactory, RuleBody};
use ward_analysis_engine::domain::check::Shape;
use ward_analysis_engine::domain::regex::JavaRegex;

pub(super) fn checks() -> Vec<(String, CheckFactory)> {
    let mut all = plain_checks(PLAIN_FIRST);
    all.extend(plain_checks(PLAIN_SECOND));
    all.extend(factories_1());
    all.extend(factories_2());
    all.extend(factories_3());
    all.extend(factories_4());
    all.extend(factories_5());
    all.extend(factories_6());
    all.extend(factories_7());
    all
}

fn plain_checks<const N: usize>(table: [Plain; N]) -> Vec<(String, CheckFactory)> {
    table
        .into_iter()
        .map(|(name, build)| (name.to_owned(), plain(build)))
        .collect()
}

const PLAIN_FIRST: [Plain; 41] = [
    (
        "implicit-functional-interface",
        design::implicit_functional_interface,
    ),
    ("simplify-boolean-expression", branches::simplify_boolean),
    ("declaration-order", branches::declaration_order),
    ("unused-private-method", private_members::unused_private_method),
    ("immutable-field", field_design::immutable_field),
    ("singular-field", field_design::singular_field),
    ("uninitialized-field", field_design::uninitialized_field),
    ("static-init-order", static_init_order::static_init_order),
    ("sync-set-unsync-get", sync_accessor::sync_set_unsync_get),
    ("put-if-absent-ignored", put_if_absent::put_if_absent_ignored),
    ("concurrent-sequence", concurrent_maps::concurrent_sequence),
    ("invalid-param", comment_tags::invalid_param),
    ("inherit-doc", inherit_doc::inherit_doc),
    ("inline-me", inline_me::inline_me),
    ("exception-flow", exception_flow::exception_flow),
    ("pattern-compile-in-loop", loop_patterns::pattern_compile_in_loop),
    ("dead-store-in-return", return_stores::dead_store_in_return),
    (
        "consecutive-appends-should-reuse",
        consecutive_appends::consecutive_appends,
    ),
    ("qualifier-count", qualifier_count::qualifier_count),
    ("static-ejb-field", ejb_statics::static_ejb_field),
    (
        "non-runtime-annotation-lookup",
        reflective_lookups::non_runtime_annotation_lookup,
    ),
    ("single-line-javadoc", javadoc_layout::single_line_javadoc),
    (
        "javadoc-content-location",
        javadoc_layout::javadoc_content_location,
    ),
    (
        "require-empty-line-before-block-tag-group",
        javadoc_layout::require_empty_line_before_block_tag_group,
    ),
    (
        "javadoc-leading-asterisk-align",
        javadoc_layout::javadoc_leading_asterisk_align,
    ),
    (
        "javadoc-missing-leading-asterisk",
        javadoc_layout::javadoc_missing_leading_asterisk,
    ),
    (
        "javadoc-missing-whitespace-after-asterisk",
        javadoc_layout::javadoc_missing_whitespace_after_asterisk,
    ),
    (
        "multiline-comment-leading-asterisk-presence",
        javadoc_layout::multiline_comment_leading_asterisk_presence,
    ),
    ("javadoc-method", comment_tags::javadoc_method),
    ("summary-javadoc", comment_tags::summary_javadoc),
    ("invalid-inline-tag", comment_tags::invalid_inline_tag),
    (
        "invalid-javadoc-position",
        comment_tags::invalid_javadoc_position,
    ),
    ("thread-resource", shared_variable::thread_resource),
    ("auto-value-order", auto_value_order::auto_value_order),
    (
        "overridable-security-check",
        security_checks::overridable_security_check,
    ),
    ("assisted-parameters", assisted_parameters::assisted_parameters),
    ("junit3-test-not-run", junit_serial::junit3_test_not_run),
    (
        "junit-parameter-method",
        junit_serial::junit_parameter_method,
    ),
    (
        "incompatible-modifiers",
        junit_serial::incompatible_modifiers,
    ),
    ("lazy-initialization", lazy_loops::lazy_initialization),
    ("loop-condition", lazy_loops::loop_condition),
];

const PLAIN_SECOND: [Plain; 43] = [
    ("private-lambda-field", lazy_loops::private_lambda_field),
    (
        "transient-field-not-restored",
        serializable_fields::transient_field_not_restored,
    ),
    (
        "bad-serializable-field",
        serializable_fields::bad_serializable_field,
    ),
    ("chaining-constructor", lifecycle::chaining_constructor),
    ("useless-void-method", branches::useless_void_method),
    ("keyset-lookup", keyset_lookup::keyset_lookup),
    ("preserve-stack-trace", branches::preserve_stack_trace),
    ("array-last-parameter", parameter_shapes::array_last_parameter),
    ("applet-constructor", applet_constructors::applet_constructor),
    ("throws-exception", broad_throws::throws_exception),
    ("jumbled-incrementer", loop_variables::jumbled_incrementer),
    ("overriding-thread-run", thread_run::overriding_thread_run),
    ("assert-on-parameter", parameter_shapes::assert_on_parameter),
    ("outer-type-filename", outer_type_filename::outer_type_filename),
    ("required-modifiers", required_modifiers::required_modifiers),
    ("control-body-braces", control_braces::control_body_braces),
    ("volatile-increment", thread_run::volatile_increment),
    ("final-parameters", parameters::final_parameters),
    ("deduplicate-constants", duplicated_constants::deduplicate_constants),
    ("array-is-stored-directly", stored_arrays::array_is_stored_directly),
    ("return-empty-collection", null_returns::return_empty_collection),
    ("premature-declaration", early_declarations::premature_declaration),
    ("detached-test-case", detached_tests::detached_test_case),
    ("unshared-boxed-lock", executor_and_locks::unshared_boxed_lock),
    (
        "assignment-to-non-final-static",
        static_assignment::assignment_to_non_final_static,
    ),
    ("equals-wrong-thing", mismatched_members::equals_wrong_thing),
    ("shift-of-sum", shift_of_sum::shift_of_sum),
    (
        "inverted-length-guard",
        inverted_length_guard::inverted_length_guard,
    ),
    ("google-right-curly", curly::google_right_curly),
    ("self-recursive-method", curly::self_recursive_method),
    ("infinite-recursion", curly::infinite_recursion),
    ("variable-can-be-inlined", curly::variable_can_be_inlined),
    (
        "local-declaration-order",
        local_order::local_declaration_order,
    ),
    (
        "synchronized-null-check",
        synchronized_null_check::synchronized_null_check,
    ),
    ("constructor-throw", constructor_throws::constructor_throw),
    ("entry-set-reuse", entry_set_reuse::entry_set_reuse),
    ("wrong-test-annotation", junit_annotations::wrong_test_annotation),
    ("annotation-reflection", reflection_queries::annotation_reflection),
    ("constant-clamp", clamps_and_masks::constant_clamp),
    ("bit-mask-comparison", clamps_and_masks::bit_mask_comparison),
    ("unused-class-literal", class_literals::unused_class_literal),
    ("final-local-variable", parameters::final_local_variable),
    (
        "unnecessary-parentheses",
        parameters::unnecessary_parentheses,
    ),
];

fn factories_1() -> Vec<(String, CheckFactory)> {
    vec![
        (
            "avoid-reassigning-loop-variables".to_owned(),
            CheckFactory::new(|body: &RuleBody| {
                let modes = (
                    body.string_or("for-reassign", "deny")?,
                    body.string_or("foreach-reassign", "deny")?,
                );
                built(
                    body,
                    loop_variables::avoid_reassigning_loop_variables(modes.0, modes.1),
                )
            }),
        ),
        (
            "magic-number".to_owned(),
            CheckFactory::new(|body: &RuleBody| {
                let mut ignored = Vec::new();
                for number in body.optional_strings("ignore-numbers")? {
                    let parsed = magic_numbers::value(&number)
                        .ok_or_else(|| BodyError::Invalid(format!("'{number}' is not a number")))?;
                    ignored.push(parsed.abs());
                }
                let options = magic_numbers::MagicOptions {
                    ignored,
                    fields: body.boolean_or("ignore-field-declaration", false)?,
                    annotations: body.boolean_or("ignore-annotation", false)?,
                    hash_code: body.boolean_or("ignore-hash-code-method", false)?,
                };
                built(body, magic_numbers::magic_number(options))
            }),
        ),
        (
            "array-range".to_owned(),
            CheckFactory::new(|body: &RuleBody| {
                let name = body.required("mode")?;
                let mode = arrays::Mode::named(&name)
                    .ok_or_else(|| BodyError::Invalid(format!("unknown array-range mode '{name}'")))?;
                built(body, arrays::array_range(mode))
            }),
        ),
        (
            "design-for-extension".to_owned(),
            CheckFactory::new(|body: &RuleBody| {
                let phrase = body.required("required-javadoc-phrase")?;
                let phrase =
                    JavaRegex::new(&phrase).map_err(|error| BodyError::Invalid(error.to_string()))?;
                built(
                    body,
                    design::design_for_extension(body.optional_strings("ignored-annotations")?, phrase),
                )
            }),
        ),
        (
            "visibility-modifier".to_owned(),
            CheckFactory::new(|body: &RuleBody| {
                let pattern = body.required("public-member-pattern")?;
                let options = design::FieldVisibility {
                    public: design::PublicFields {
                        final_allowed: body.boolean_or("allow-public-final-fields", false)?,
                        immutable_allowed: body.boolean_or("allow-public-immutable-fields", false)?,
                    },
                    package_allowed: body.boolean_or("package-allowed", false)?,
                    protected_allowed: body.boolean_or("protected-allowed", false)?,
                    public_member: JavaRegex::new(&pattern)
                        .map_err(|error| BodyError::Invalid(error.to_string()))?,
                    ignored_annotations: body.optional_strings("ignore-annotation-canonical-names")?,
                    immutable_types: body.optional_strings("immutable-class-canonical-names")?,
                };
                built(body, design::visibility_modifier(options))
            }),
        ),
    ]
}

fn factories_2() -> Vec<(String, CheckFactory)> {
    vec![
        (
            "static-initialization".to_owned(),
            CheckFactory::new(|body: &RuleBody| {
                let mode = body.required("mode")?;
                let circular = match mode.as_str() {
                    "circular" => true,
                    "superclass-uses-subclass" => false,
                    other => {
                        return Err(BodyError::Invalid(format!(
                            "unknown static-initialization mode '{other}'"
                        )));
                    }
                };
                built(body, initialization::static_initialization(circular))
            }),
        ),
        (
            "proper-logger".to_owned(),
            CheckFactory::new(|body: &RuleBody| {
                let names = lifecycle::LoggerNames {
                    class: body.string_or("logger-class", "org.apache.commons.logging.Log")?,
                    static_name: body.string_or("static-logger-name", "LOG")?,
                    instance_name: body.string_or("logger-name", "log")?,
                };
                built(body, lifecycle::proper_logger(names))
            }),
        ),
        (
            "unused-private-field".to_owned(),
            CheckFactory::new(|body: &RuleBody| {
                let unread = match body.required("mode")?.as_str() {
                    "unread" => true,
                    "unused" => false,
                    other => {
                        return Err(BodyError::Invalid(format!(
                            "unknown unused-private-field mode '{other}'"
                        )));
                    }
                };
                built(body, private_members::unused_private_field(unread))
            }),
        ),
        (
            "field-access".to_owned(),
            CheckFactory::new(|body: &RuleBody| {
                let name = body.required("mode")?;
                let mode = field_checks::Mode::named(&name)
                    .ok_or_else(|| BodyError::Invalid(format!("unknown field-access mode '{name}'")))?;
                built(body, field_checks::field_access(mode))
            }),
        ),
        (
            "synchronized-on-updated-field".to_owned(),
            CheckFactory::new(|body: &RuleBody| {
                built(
                    body,
                    field_checks::synchronized_on_updated_field(
                        body.boolean_or("guarding-only", false)?,
                    ),
                )
            }),
        ),
        (
            "super-constructor-read".to_owned(),
            CheckFactory::new(|body: &RuleBody| built(body, field_checks::super_constructor_read())),
        ),
        (
            "servlet-field".to_owned(),
            CheckFactory::new(|body: &RuleBody| {
                built(
                    body,
                    serializable_fields::servlet_field(
                        body.boolean_or("struts", false)?,
                        body.boolean_or("mutable", false)?,
                    ),
                )
            }),
        ),
    ]
}

fn factories_3() -> Vec<(String, CheckFactory)> {
    vec![
        (
            "inner-serializable".to_owned(),
            CheckFactory::new(|body: &RuleBody| {
                built(
                    body,
                    serializable_fields::inner_serializable(body.boolean_or("outer-serializable", false)?),
                )
            }),
        ),
        (
            "hidden-field".to_owned(),
            CheckFactory::new(|body: &RuleBody| {
                let options = hidden_field::HiddenOptions {
                    ignore_constructor_parameter: body
                        .boolean_or("ignore-constructor-parameter", false)?,
                    ignore_setter: body.boolean_or("ignore-setter", false)?,
                };
                built(body, hidden_field::hidden_field(options))
            }),
        ),
        (
            "static-field-writes".to_owned(),
            CheckFactory::new(|body: &RuleBody| {
                let types = JavaRegex::new(&body.string_or("types", "")?)
                    .map_err(|error| BodyError::Invalid(error.to_string()))?;
                built(
                    body,
                    serializable_fields::static_field_writes(body.required("mode")?, types.into()),
                )
            }),
        ),
        (
            "lazy-static-init".to_owned(),
            CheckFactory::new(|body: &RuleBody| {
                let name = body.required("mode")?;
                let mode = lazy_init_and_wait::LazyMode::named(&name).ok_or_else(|| {
                    BodyError::Invalid(format!("unknown lazy-static-init mode '{name}'"))
                })?;
                built(body, lazy_init_and_wait::lazy_static_init(mode))
            }),
        ),
        (
            "wait-context".to_owned(),
            CheckFactory::new(|body: &RuleBody| {
                let name = body.required("mode")?;
                let mode = lazy_init_and_wait::WaitMode::named(&name)
                    .ok_or_else(|| BodyError::Invalid(format!("unknown wait-context mode '{name}'")))?;
                built(body, lazy_init_and_wait::wait_context(mode))
            }),
        ),
        ("scoped-shape".to_owned(), CheckFactory::new(scoped_shape)),
        (
            "unsynchronized-static-formatter".to_owned(),
            CheckFactory::new(|body: &RuleBody| {
                built(body, lazy_init_and_wait::unsynchronized_static_formatter())
            }),
        ),
        (
            "serial-constructor".to_owned(),
            CheckFactory::new(|body: &RuleBody| {
                built(
                    body,
                    junit_serial::serial_constructor(body.required("mode")? == "externalizable"),
                )
            }),
        ),
        (
            "sealed-field-use".to_owned(),
            CheckFactory::new(|body: &RuleBody| {
                let name = body.required("mode")?;
                let usage = sealed_field_use::Use::named(&name).ok_or_else(|| {
                    BodyError::Invalid(format!("unknown sealed-field-use mode '{name}'"))
                })?;
                built(body, sealed_field_use::sealed_field_use(usage))
            }),
        ),
        (
            "static-write-from-instance".to_owned(),
            CheckFactory::new(|body: &RuleBody| {
                built(
                    body,
                    static_writes::static_write_from_instance(body.required("mode")? == "locked"),
                )
            }),
        ),
    ]
}

fn factories_4() -> Vec<(String, CheckFactory)> {
    vec![
        (
            "shared-variable".to_owned(),
            CheckFactory::new(|body: &RuleBody| {
                let mode = body.required("mode")?;
                let mode = shared_variable::Mode::named(&mode).ok_or_else(|| {
                    BodyError::Invalid(format!("unknown shared-variable mode {mode}"))
                })?;
                built(body, shared_variable::shared_variable(mode))
            }),
        ),
        (
            "class-shape".to_owned(),
            CheckFactory::new(|body: &RuleBody| {
                let mode = body.required("mode")?;
                let mode = class_shape::Mode::named(&mode)
                    .ok_or_else(|| BodyError::Invalid(format!("unknown class-shape mode {mode}")))?;
                built(body, class_shape::class_shape(mode))
            }),
        ),
        (
            "covariant-compare-to".to_owned(),
            CheckFactory::new(|body: &RuleBody| {
                built(
                    body,
                    covariant_compare_to::covariant_compare_to(body.boolean_or("abstract-class", false)?),
                )
            }),
        ),
        (
            "guarded-by".to_owned(),
            CheckFactory::new(|body: &RuleBody| {
                built(
                    body,
                    guarded_by::guarded_by(body.boolean_or("skip-private", false)?),
                )
            }),
        ),
        (
            "javadoc-tag-continuation-indentation".to_owned(),
            CheckFactory::new(|body: &RuleBody| {
                built(
                    body,
                    comment_tags::tag_continuation_indentation(body.integer("offset")?),
                )
            }),
        ),
        (
            "non-empty-atclause-description".to_owned(),
            CheckFactory::new(|body: &RuleBody| {
                built(
                    body,
                    comment_tags::non_empty_atclause_description(
                        body.strings("javadoc-tokens")?.into_iter().collect(),
                    ),
                )
            }),
        ),
        (
            "atclause-order".to_owned(),
            CheckFactory::new(|body: &RuleBody| {
                let kinds = body
                    .optional_strings("target")?
                    .into_iter()
                    .map(|token| javadoc_kind(&token))
                    .collect();
                let modifiers = body.strings("modifiers")?.into_iter().collect();
                built(
                    body,
                    comment_tags::atclause_order(
                        kinds,
                        modifiers,
                        // The list is an order, so it is read as written, not sorted.
                        if body.contains("tag-order") { body.string_list("tag-order")? } else { Vec::new() },
                    ),
                )
            }),
        ),
        ("unsafe-class-use".to_owned(), plain(unsafe_class::unsafe_class_use)),
        (
            "unsafe-lock-object".to_owned(),
            plain(lock_exposure::unsafe_lock_object),
        ),
    ]
}

fn factories_5() -> Vec<(String, CheckFactory)> {
    vec![
        (
            "unsafe-view-lock".to_owned(),
            plain(lock_exposure::unsafe_view_lock),
        ),
        ("guarded-shape".to_owned(), CheckFactory::new(guarded)),
        (
            "lock-scope-call".to_owned(),
            CheckFactory::new(|body: &RuleBody| {
                let call = JavaRegex::new(&body.required("call")?)
                    .map_err(|error| BodyError::Invalid(error.to_string()))?;
                let presence = |key: &str| -> Result<lock_scope::Presence, BodyError> {
                    let name = body.string_or(key, "any")?;
                    lock_scope::Presence::named(&name)
                        .ok_or_else(|| BodyError::Invalid(format!("unknown {key} presence {name}")))
                };
                built(
                    body,
                    lock_scope::lock_scope_call(call, presence("lock")?, presence("loop")?),
                )
            }),
        ),
        (
            "javadoc-paragraph".to_owned(),
            CheckFactory::new(|body: &RuleBody| {
                built(
                    body,
                    javadoc_layout::javadoc_paragraph(body.boolean_or("markdown", false)?),
                )
            }),
        ),
        (
            "npath".to_owned(),
            CheckFactory::new(|body: &RuleBody| {
                built(
                    body,
                    npath::npath(u64::try_from(body.integer("max")?).unwrap_or(u64::MAX)),
                )
            }),
        ),
        (
            "package-coupling".to_owned(),
            CheckFactory::new(|body: &RuleBody| {
                built(
                    body,
                    accessors::package_coupling(body.optional_strings("packages")?),
                )
            }),
        ),
        (
            "accessor-method-generation".to_owned(),
            CheckFactory::new(|body: &RuleBody| {
                built(
                    body,
                    accessors::accessor_method_generation(body.integer("java-release")?),
                )
            }),
        ),
        (
            "scheduled-pool-without-core-threads".to_owned(),
            CheckFactory::new(|body: &RuleBody| {
                built(
                    body,
                    executor_and_locks::scheduled_pool_without_core_threads(body.integer("java-release")?),
                )
            }),
        ),
        (
            "accessor-class-generation".to_owned(),
            CheckFactory::new(|body: &RuleBody| {
                built(
                    body,
                    accessors::accessor_class_generation(body.integer("java-release")?),
                )
            }),
        ),
    ]
}

fn factories_6() -> Vec<(String, CheckFactory)> {
    vec![
        (
            "ncss".to_owned(),
            CheckFactory::new(|body: &RuleBody| {
                let limit = |key: &str| -> Result<usize, BodyError> { body.integer(key) };
                built(
                    body,
                    statement_counts::ncss(
                        limit("method-maximum")?,
                        limit("class-maximum")?,
                        limit("file-maximum")?,
                    ),
                )
            }),
        ),
        (
            "fall-through".to_owned(),
            CheckFactory::new(|body: &RuleBody| {
                built(
                    body,
                    branches::fall_through(body.boolean_or("check-last-group", false)?),
                )
            }),
        ),
        (
            "if-literal".to_owned(),
            CheckFactory::new(|body: &RuleBody| {
                built(
                    body,
                    literal_conditions::if_literal(body.optional_strings("ignore-magic-numbers")?),
                )
            }),
        ),
        (
            "equals-avoid-null".to_owned(),
            CheckFactory::new(|body: &RuleBody| {
                built(
                    body,
                    avoid_null::equals_avoid_null(body.boolean_or("ignore-equals-ignore-case", false)?),
                )
            }),
        ),
        (
            "boolean-operators".to_owned(),
            with_limit("max", boolean_chains::boolean_operators),
        ),
        (
            "unused-formal-parameter".to_owned(),
            CheckFactory::new(|body: &RuleBody| {
                built(
                    body,
                    parameters::unused_formal_parameter(body.boolean_or("check-all", false)?),
                )
            }),
        ),
        (
            "method-count".to_owned(),
            CheckFactory::new(|body: &RuleBody| {
                let limits = parameters::MethodLimits {
                    total: body.integer("max-total")?,
                    private: body.integer("max-private")?,
                    package: body.integer("max-package")?,
                    protected: body.integer("max-protected")?,
                    public: body.integer("max-public")?,
                };
                built(body, parameters::method_count(limits))
            }),
        ),
        (
            "unit-test-lifecycle".to_owned(),
            CheckFactory::new(|body: &RuleBody| {
                let find = junit_annotations::unit_test_lifecycle(
                    body.required("method")?,
                    body.strings("annotations")?.into_iter().collect(),
                    body.boolean_or("junit4-only", false)?,
                );
                built(body, find)
            }),
        ),
    ]
}

/// Nodes of a shape that what a name means does not make harmless.
fn scoped_shape(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    let shapes = body
        .strings("shape")?
        .iter()
        .map(|shape| Shape::parse(shape).map_err(BodyError::Invalid))
        .collect::<Result<Vec<_>, _>>()?;
    let name = body.required("unless")?;
    let unless = scoped_shape::Unless::named(&name)
        .ok_or_else(|| BodyError::Invalid(format!("unknown scoped-shape exception '{name}'")))?;
    built(body, scoped_shape::scoped_shape(body.required("kind")?, shapes, unless))
}

fn factories_7() -> Vec<(String, CheckFactory)> {
    vec![
        (
            "member-named-after-class".to_owned(),
            CheckFactory::new(|body: &RuleBody| {
                let find = match body.required("member")?.as_str() {
                    "field" => named_after_class::field_named_after_class(),
                    "method" => named_after_class::method_named_after_class(),
                    other => {
                        return Err(BodyError::Invalid(format!(
                            "member must be field or method: {other}"
                        )));
                    }
                };
                built(body, find)
            }),
        ),
        (
            "left-curly".to_owned(),
            CheckFactory::new(|body: &RuleBody| {
                built(
                    body,
                    curly::left_curly(body.boolean_or("ignore-enums", false)?),
                )
            }),
        ),
        (
            "right-curly".to_owned(),
            CheckFactory::new(|body: &RuleBody| {
                let alone = match body.required("option")?.as_str() {
                    "alone" => true,
                    "same" => false,
                    other => {
                        return Err(BodyError::Invalid(format!(
                            "option must be same or alone, not {other}"
                        )));
                    }
                };
                built(body, curly::right_curly(alone))
            }),
        ),
        (
            "equals-hash-code".to_owned(),
            CheckFactory::new(|body: &RuleBody| {
                let kinds = body.optional_strings("kinds")?;
                built(
                    body,
                    hash_code_pairs::equals_hash_code(kinds, body.boolean_or("at-type", false)?),
                )
            }),
        ),
        (
            "overload-methods-declaration-order".to_owned(),
            CheckFactory::new(|body: &RuleBody| {
                let order = if body.boolean_or("order-by-increasing-parameter-count", false)? {
                    overload_order::OverloadOrder::ByArity
                } else {
                    overload_order::OverloadOrder::Grouped
                };
                built(body, overload_order::overload_methods_declaration_order(order))
            }),
        ),
    ]
}

fn javadoc_kind(token: &str) -> String {
    match token {
        "CLASS_DEF" => "classDeclaration",
        "INTERFACE_DEF" => "interfaceDeclaration",
        "ENUM_DEF" => "enumDeclaration",
        "RECORD_DEF" => "recordDeclaration",
        "METHOD_DEF" => "methodDeclaration",
        "CTOR_DEF" => "constructorDeclaration",
        "COMPACT_CTOR_DEF" => "compactConstructorDeclaration",
        "VARIABLE_DEF" => "fieldDeclaration",
        other => other,
    }
    .to_owned()
}

fn guarded(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    let shapes = body
        .strings("shape")?
        .iter()
        .map(|text| Shape::parse(text).map_err(BodyError::Invalid))
        .collect::<Result<Vec<_>, _>>()?;
    let name = body.required("unless")?;
    let guard = Guard::named(&name).ok_or_else(|| BodyError::Invalid(format!("unless: unknown guard {name}")))?;
    let forbidden = Forbidden {
        kinds: body.strings("kinds")?.into_iter().collect(),
        shapes,
        modifiers: body.optional_strings("modifiers")?.into_iter().collect(),
    };
    built(body, guarded_shape::guarded_shape(forbidden, guard))
}
