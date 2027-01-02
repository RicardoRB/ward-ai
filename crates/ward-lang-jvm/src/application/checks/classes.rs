//! The factories of the classes checks.
use super::factories::{Plain, built, hit_finder, message_only, plain_and_low};
use crate::domain::checks::classes::{
    abstract_methods, accessors, applet_constructors, bean_checks as beans, class_contracts, class_shape,
    constructors, declaration_style, design, immutable_class, initialization, inner_class_use,
    interface_constants, interface_types, lifecycle, private_outer_access, singletons, static_init_order,
    subclass_initialization,
};
use crate::domain::checks::classes::redundant_interface::redundant_interface;
use crate::domain::checks::classes::static_instantiation::{need, static_class_instantiation};
use crate::domain::checks::finder_checks::{Find, FindCheck, TypedCheck, TypedHitCheck};
use std::collections::BTreeMap;
use ward_analysis_engine::application::rule::{BodyError, BuiltCheck, CheckFactory, RuleBody};
use ward_analysis_engine::domain::regex::JavaRegex;

const PLAIN: [Plain; 19] = [
    ("input-stream-slow-multibyte-read", class_contracts::input_stream_slow_multibyte_read),
    ("override-throwable-to-string", class_contracts::override_throwable_to_string),
    ("equals-unsafe-cast", class_contracts::equals_unsafe_cast),
    ("redundant-interface", redundant_interface),
    ("class-initialization-deadlock", subclass_initialization::class_initialization_deadlock),
    ("at-least-one-constructor", declaration_style::at_least_one_constructor),
    ("avoid-field-name-matching-method-name", declaration_style::avoid_field_name_matching_method_name),
    ("unnecessary-permits-clause", declaration_style::unnecessary_permits_clause),
    ("interface-with-only-statics", declaration_style::interface_with_only_statics),
    ("non-final-static-field", declaration_style::non_final_static_field),
    ("redundant-override", declaration_style::redundant_override),
    ("unnecessary-final", declaration_style::unnecessary_final),
    ("comment-default-access-modifier", declaration_style::comment_default_access_modifier),
    ("implicit-functional-interface", design::implicit_functional_interface),
    ("static-init-order", static_init_order::static_init_order),
    ("chaining-constructor", lifecycle::chaining_constructor),
    ("applet-constructor", applet_constructors::applet_constructor),
    ("empty-method-in-abstract-class", abstract_methods::empty_method_in_abstract_class),
    ("unnecessary-constructor", constructors::unnecessary_constructor),
];

/// Checks that decide from a name as written, so they report with low certainty.
const NAMED: [Plain; 3] = [
    ("thread-local-usage", declaration_style::thread_local_usage),
    ("do-not-use-threads", declaration_style::do_not_use_threads),
    ("jdk-obsolete", declaration_style::jdk_obsolete),
];

const FINDS: [(&str, Find); 2] = [
    ("single-method-singleton", singletons::SINGLE_METHOD_SINGLETON),
    ("constants-in-interface", interface_constants::CONSTANTS_IN_INTERFACE),
];

pub(super) fn checks() -> BTreeMap<String, CheckFactory> {
    let mut all = plain_and_low(&PLAIN, &NAMED);
    all.extend(FINDS
        .into_iter()
        .map(|(name, find)| (name.to_owned(), message_only(find))));
    all.extend(first_factories());
    all.extend(second_factories());
    all
}

fn first_factories() -> BTreeMap<String, CheckFactory> {
    BTreeMap::from([
        (
            "privileged-parameter-call".to_owned(),
            hit_finder(beans::privileged_need, beans::privileged_parameter_call),
        ),
        ("invalid-java-bean".to_owned(), CheckFactory::new(invalid_java_bean)),
        ("inner-class-use".to_owned(), CheckFactory::new(inner_class_use)),
        ("private-outer-access".to_owned(), CheckFactory::new(private_outer_access)),
        ("errorprone-immutable".to_owned(), CheckFactory::new(errorprone_immutable)),
        ("static-class-instantiation".to_owned(), CheckFactory::new(static_class_instantiation_check)),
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
            "class-shape".to_owned(),
            CheckFactory::new(|body: &RuleBody| {
                let mode = body.required("mode")?;
                let mode = class_shape::Mode::named(&mode)
                    .ok_or_else(|| BodyError::Invalid(format!("unknown class-shape mode {mode}")))?;
                built(body, class_shape::class_shape(mode))
            }),
        ),
    ])
}

fn second_factories() -> BTreeMap<String, CheckFactory> {
    BTreeMap::from([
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
            "accessor-class-generation".to_owned(),
            CheckFactory::new(|body: &RuleBody| {
                built(
                    body,
                    accessors::accessor_class_generation(body.integer("java-release")?),
                )
            }),
        ),
        ("call-super".to_owned(), CheckFactory::new(call_super)),
        (
            "interface-is-type".to_owned(),
            CheckFactory::new(|body: &RuleBody| {
                built(
                    body,
                    interface_types::interface_is_type(body.boolean_or("allow-marker-interfaces", false)?),
                )
            }),
        ),
        (
            "hide-utility-class-constructor".to_owned(),
            CheckFactory::new(|body: &RuleBody| {
                built(
                    body,
                    constructors::hide_utility_class_constructor(
                        body.optional_strings("ignore-annotated-by")?,
                    ),
                )
            }),
        ),
    ])
}

fn invalid_java_bean(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    let packages = body.optional_strings("packages")?;
    Ok(BuiltCheck::Unit(Box::new(FindCheck::new(
        body.required("message")?,
        beans::invalid_java_bean(packages),
    ))))
}

fn inner_class_use(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    let find = inner_class_use::inner_class_use(
        body.boolean_or("anonymous", false)?,
        body.boolean_or("constructor-only", false)?,
    );
    built(body, find)
}

fn private_outer_access(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    built(body, private_outer_access::private_outer_access())
}

fn errorprone_immutable(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    built(
        body,
        immutable_class::immutable(
            body.optional_strings("annotations")?,
            body.boolean_or("final-only", false)?,
        ),
    )
}

fn static_class_instantiation_check(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    Ok(BuiltCheck::Unit(Box::new(TypedCheck::new(
        body.required("message")?,
        need(),
        static_class_instantiation(),
    ))))
}

fn call_super(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    let position = body.required("position")?;
    let first = match position.as_str() {
        "first" => true,
        "last" => false,
        other => {
            return Err(BodyError::Invalid(format!(
                "unknown call-super position '{other}'"
            )));
        }
    };
    let find = crate::domain::checks::classes::lifecycle::call_super(
        first,
        body.strings("methods")?,
        body.strings("ancestors")?,
    );
    let check = TypedHitCheck::new(
        body.required("message")?,
        crate::domain::checks::classes::lifecycle::call_super_need(),
        find,
    );
    Ok(BuiltCheck::Unit(Box::new(check)))
}
