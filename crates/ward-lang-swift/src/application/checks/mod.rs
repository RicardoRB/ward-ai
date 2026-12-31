//! The declarative checks that only Swift rules use, and the providers a Swift run registers.
pub mod taint;

use crate::domain::checks::enumerated::UnusedEnumerated;
use crate::domain::checks::unsafe_public::UnsafePublicFunction;
use crate::domain::checks::discardable;
use crate::domain::checks::distance;
use crate::domain::checks::layout::{self, DeploymentTarget};
use crate::domain::checks::commented_out_code::{CommentedOutCode, ParseFragment};
use crate::domain::checks::flag_callers::FlagParameterCheck;
use crate::domain::checks::over_facts::OverFacts;
use crate::domain::checks::repeated_block;
use crate::domain::checks::{xct_matchers, optional_booleans, optional_collections, contents, documentation, redundant};
use crate::domain::checks::sources;
use crate::domain::checks::array_init::ArrayInit;
use crate::domain::checks::disjoint::IsDisjoint;
use crate::domain::checks::key_paths::BlockBasedKvo;
use crate::domain::checks::collection_literals::EmptyCollectionLiteral;
use crate::domain::checks::notification_center::NotificationCenterDetachment;
use crate::domain::checks::secured;
use crate::domain::checks::{attribute_lines, braces, npath, self_references, shorthand};
use crate::domain::checks::support::{Find, FindCheck, UnitFind, UnitFindCheck, UnitValueCheck, UnitValueFind, ValueCheck, ValueFind};
use crate::domain::checks::types::{self, FinalTestCase};
use crate::domain::checks::expressions::{self, WeakRandom};
use crate::domain::checks::asynchrony::AsyncWithoutAwait;
use crate::domain::checks::setter_requirements::UnusedSetterValue;
use crate::domain::checks::trailing_closures::TrailingClosure;
use crate::domain::checks::magic::NoMagicNumbers;
use crate::domain::checks::nil_coalescing::RedundantNilCoalescing;
use crate::domain::checks::sequences::TypesafeArrayInit;
use crate::domain::checks::scoped::{self, CaptureVariable, HiddenField, UnusedClosureParameter};
use ward_analysis_engine::domain::check::{UnusedParameterCheck, VariableDistanceCheck};
use crate::domain::checks::{concurrency, default_parameters, escaping, file_types, quick, shadowing};
use crate::domain::checks::{access, accessors, comments, conditions, declarations, docs, files, members};
use std::collections::BTreeMap;
use ward_analysis_api::domain::ir::{Span, SyntaxNode};
use ward_analysis_engine::application::rule::{
    BodyError, BuiltCheck, CheckFactory, CheckProvider, CoreCheckProvider,
};

/// The checks that report the rule's message at each place one finder returns.
const FINDERS: &[(&str, Find)] = &[
    ("swift-redundant-self", crate::domain::checks::redundant_self::redundant_self),
    ("swift-discouraged-default-parameter", default_parameters::discouraged_default_parameter),
    ("swift-unneeded-escaping", escaping::unneeded_escaping),
    ("swift-variable-shadowing", shadowing::variable_shadowing),
    ("swift-quick-discouraged-call", quick::quick_discouraged_call),
    ("swift-empty-xctest-method", quick::empty_test_method),
    ("swift-quick-discouraged-focused-test", quick::quick_focused_test),
    ("swift-incompatible-concurrency-annotation", concurrency::incompatible_concurrency_annotation),
    ("swift-unused-definition", whole_run),
    ("swift-cookie-missing-secure", secured::cookie_missing_secure),
    ("swift-untrusted-deserialization", secured::untrusted_deserialization),
    ("swift-tls-verification-disabled", secured::unverified_tls),
    ("swift-duplicate-imports", declarations::duplicate_imports),
    ("swift-control-statement", conditions::control_statement),
    ("swift-redundant-discardable-let", discardable::redundant_discardable_let),
    ("swift-unnecessary-parentheses", conditions::unnecessary_parentheses),
    ("swift-accessibility-trait-for-button", crate::domain::checks::gestures::tap_without_trait),
    ("swift-discarded-observer", crate::domain::checks::returned::discarded_observer),
    ("swift-unhandled-throwing-task", crate::domain::checks::returned::unhandled_task),
    (
        "swift-duplicate-enum-cases",
        declarations::duplicate_enum_cases,
    ),
    ("swift-for-where", declarations::for_where),
    ("swift-missing-docs", docs::missing_docs),
    ("swift-doc-summary", documentation::doc_summary),
    ("swift-empty-atclause", documentation::empty_atclause),
    ("swift-redundant-internal", members::redundant_internal),
    ("swift-unneeded-override", redundant::unneeded_override),
    ("swift-unneeded-synthesized-initializer", redundant::unneeded_synthesized_initializer),
    ("swift-generic-type-name", declarations::generic_type_name),
    (
        "swift-switch-case-on-newline",
        members::switch_case_on_newline,
    ),
    (
        "swift-static-over-final-class",
        members::static_over_final_class,
    ),
    ("swift-redundant-sendable", members::redundant_sendable),
    (
        "swift-redundant-void-return",
        members::redundant_void_return,
    ),
    (
        "swift-duplicate-conditions",
        conditions::duplicate_conditions,
    ),
    (
        "swift-duplicated-dictionary-key",
        conditions::duplicated_dictionary_key,
    ),
    (
        "swift-blanket-disable-command",
        conditions::blanket_disable_command,
    ),
    ("swift-explicit-acl", access::explicit_acl),
    ("swift-static-operator", crate::domain::checks::operators::static_operator),
    ("swift-let-var-whitespace", access::let_var_whitespace),
    ("swift-implicit-return", types::implicit_return),
    (
        "swift-nsobject-prefer-isequal",
        types::nsobject_prefer_isequal,
    ),
    ("swift-sorted-enum-cases", layout::sorted_enum_cases),
    ("swift-xct-specific-matcher", xct_matchers::specific_matcher),
    (
        "swift-discouraged-optional-collection",
        optional_collections::discouraged_optional_collection,
    ),
    (
        "swift-discouraged-optional-boolean",
        optional_booleans::discouraged_optional_boolean,
    ),
    ("swift-right-curly", layout::right_curly),
    (
        "swift-closure-parameter-position",
        layout::closure_parameter_position,
    ),
    (
        "swift-anonymous-argument-in-multiline-closure",
        expressions::anonymous_argument,
    ),
    (
        "swift-void-function-in-ternary",
        expressions::void_function_in_ternary,
    ),
    ("swift-valid-ibinspectable", accessors::valid_ibinspectable),
    ("swift-orphaned-doc-comment", comments::orphaned_doc_comment),
    ("swift-parameter-alignment", layout::parameter_alignment),
    ("swift-one-declaration-per-file", files::one_declaration_per_file),
    ("swift-single-test-class", files::single_test_class),
    ("swift-conditional-returns-on-newline", files::conditional_returns_on_newline),
    ("swift-no-grouping-extension", files::no_grouping_extension),
    ("swift-multiline-call-arguments", files::multiline_call_arguments),
    ("swift-convenience-type", files::convenience_type),
    ("swift-operator-usage-whitespace", files::operator_usage_whitespace),
    ("swift-array-trailing-comma", sources::array_trailing_comma),
    ("swift-trailing-comment", comments::trailing_comment),
    ("swift-local-doc-comment", comments::local_doc_comment),
    (
        "swift-vertical-parameter-alignment-on-call",
        files::vertical_parameter_alignment_on_call,
    ),
    ("swift-annotation-on-same-line", attribute_lines::annotation_on_same_line),
    ("swift-attributes", attribute_lines::attributes),
    ("swift-contrasted-opening-brace", braces::contrasted_opening_brace),
    ("swift-extension-access-modifier", access::extension_access_modifier),
    ("swift-shorthand-argument", shorthand::shorthand_argument),
    (
        "swift-prefer-self-in-static-references",
        self_references::prefer_self_in_static_references,
    ),
    (
        "swift-unnecessary-nil-check-with-type-test",
        conditions::unnecessary_nil_check_with_type_test,
    ),
    ("swift-repeated-statement-block", repeated_block::repeated_statement_block),
];

/// The checks that need the file as well as its tree.
const UNIT_FINDERS: &[(&str, UnitFind)] = &[
    ("swift-file-types-order", file_types::file_types_order),
    ("swift-newline-at-end-of-file", sources::newline_at_end_of_file),
    ("swift-line-ending", sources::line_ending),
    ("swift-file-name-no-space", sources::file_name_no_space),
];

/// The checks that need the file as well as its tree and whose message names a value.
const UNIT_VALUE_FINDERS: &[(&str, &str, UnitValueFind)] = &[("swift-file-name", "{value}", sources::file_name)];

/// The finders whose message names a value, with the placeholder that stands for it.
const VALUE_FINDERS: &[(&str, &str, ValueFind)] = &[
    ("swift-constructor-group", "{value}", documentation::constructor_group),
    ("swift-import-sort", "{value}", documentation::import_sort),
    ("swift-javadoc-method", "{value}", documentation::javadoc_method),
    ("swift-type-contents-order", "{kind}", contents::type_contents_order),
    ("swift-n-path-complexity", "{value}", npath::n_path_complexity),
];

/// `swift-unused-definition` reads every file's summary in the whole-run symbols pass, so over one
/// file it finds nothing.
fn whole_run(_root: &SyntaxNode) -> Vec<Span> {
    Vec::new()
}

fn value_finder(mark: &'static str, find: ValueFind) -> CheckFactory {
    CheckFactory::new(move |body| Ok(BuiltCheck::Unit(Box::new(ValueCheck::new(body.required("message")?, mark, find)))))
}

fn unit_value_finder(mark: &'static str, find: UnitValueFind) -> CheckFactory {
    CheckFactory::new(move |body| Ok(BuiltCheck::Unit(Box::new(UnitValueCheck::new(body.required("message")?, mark, find)))))
}

fn unit_finder(find: UnitFind) -> CheckFactory {
    CheckFactory::new(move |body| Ok(BuiltCheck::Unit(Box::new(UnitFindCheck::new(body.required("message")?, find)))))
}

fn finder(find: Find) -> CheckFactory {
    CheckFactory::new(move |body| {
        Ok(BuiltCheck::Unit(Box::new(FindCheck::new(
            body.required("message")?,
            find,
        ))))
    })
}

/// The checks of the Swift module; `parse` reads the code that a comment may hold.
#[derive(Debug, Clone, Copy)]
pub struct SwiftCheckProvider {
    parse: ParseFragment,
}

impl CheckProvider for SwiftCheckProvider {
    fn name(&self) -> &str {
        "swift"
    }

    fn checks(&self) -> BTreeMap<String, CheckFactory> {
        let mut checks: BTreeMap<String, CheckFactory> = FINDERS
            .iter()
            .map(|(name, find)| ((*name).to_owned(), finder(*find)))
            .chain(UNIT_FINDERS.iter().map(|(name, find)| ((*name).to_owned(), unit_finder(*find))))
            .chain(UNIT_VALUE_FINDERS.iter().map(|(name, mark, find)| ((*name).to_owned(), unit_value_finder(mark, *find))))
            .chain(VALUE_FINDERS.iter().map(|(name, mark, find)| ((*name).to_owned(), value_finder(mark, *find))))
            .collect();
        register_project_checks(&mut checks);
        register_unit_checks(&mut checks);
        let parse = self.parse;
        checks.insert(
            "swift-commented-out-code".to_owned(),
            CheckFactory::new(move |body| Ok(BuiltCheck::Unit(Box::new(CommentedOutCode::new(parse, body.required("message")?))))),
        );
        checks
    }
}

fn register_project_checks(checks: &mut BTreeMap<String, CheckFactory>) {
    checks.insert(
        "swift-flag-parameter".to_owned(),
        CheckFactory::new(|body| Ok(BuiltCheck::Project(Box::new(OverFacts(FlagParameterCheck::new(body.required("message")?)))))),
    );
    checks.insert(
        "swift-final-test-case".to_owned(),
        CheckFactory::new(|body| {
            let message = body.required("message")?;
            Ok(BuiltCheck::Project(Box::new(OverFacts(FinalTestCase { message }))))
        }),
    );
    checks.insert(
        "swift-unused-parameter".to_owned(),
        CheckFactory::new(|body| {
            let message = body.required("message")?;
            Ok(BuiltCheck::Unit(Box::new(UnusedParameterCheck::new(message, scoped::plain_function))))
        }),
    );
    checks.insert(
        "swift-unused-closure-parameter".to_owned(),
        CheckFactory::new(|body| {
            let message = body.required("message")?;
            Ok(BuiltCheck::Unit(Box::new(UnusedClosureParameter { message })))
        }),
    );
    checks.insert(
        "swift-unused-setter-value".to_owned(),
        CheckFactory::new(|body| {
            let message = body.required("message")?;
            Ok(BuiltCheck::Project(Box::new(OverFacts(UnusedSetterValue { message }))))
        }),
    );
    checks.insert(
        "swift-async-without-await".to_owned(),
        CheckFactory::new(|body| {
            let message = body.required("message")?;
            Ok(BuiltCheck::Project(Box::new(OverFacts(AsyncWithoutAwait { message }))))
        }),
    );
    checks.insert(
        "swift-trailing-closure".to_owned(),
        CheckFactory::new(|body| {
            let message = body.required("message")?;
            Ok(BuiltCheck::Project(Box::new(OverFacts(TrailingClosure { message }))))
        }),
    );
    checks.insert(
        "swift-no-magic-numbers".to_owned(),
        CheckFactory::new(|body| {
            let mut ignore = Vec::new();
            for entry in body.optional_strings("ignore-numbers")? {
                let number = entry.parse::<f64>().map_err(|_| BodyError::Invalid(format!("'ignore-numbers' entry '{entry}' is not a number")))?;
                ignore.push(number);
            }
            let parents = body.optional_strings("test-parent-classes")?;
            let message = body.required("message")?;
            Ok(BuiltCheck::Unit(Box::new(NoMagicNumbers::new(&ignore, parents, message))))
        }),
    );
}

fn register_unit_checks(checks: &mut BTreeMap<String, CheckFactory>) {
    register_receiver_checks(checks);
    checks.insert(
        "swift-redundant-nil-coalescing".to_owned(),
        CheckFactory::new(|body| {
            let message = body.required("message")?;
            Ok(BuiltCheck::Unit(Box::new(RedundantNilCoalescing { message })))
        }),
    );
    checks.insert(
        "swift-typesafe-array-init".to_owned(),
        CheckFactory::new(|body| {
            let message = body.required("message")?;
            Ok(BuiltCheck::Unit(Box::new(TypesafeArrayInit { message })))
        }),
    );
    checks.insert(
        "swift-hidden-field".to_owned(),
        CheckFactory::new(|body| {
            let message = body.required("message")?;
            Ok(BuiltCheck::Unit(Box::new(HiddenField { message })))
        }),
    );
    checks.insert(
        "swift-capture-variable".to_owned(),
        CheckFactory::new(|body| {
            let message = body.required("message")?;
            Ok(BuiltCheck::Unit(Box::new(CaptureVariable { message })))
        }),
    );
    checks.insert(
        "swift-variable-distance".to_owned(),
        CheckFactory::new(|body| {
            let max = body.integer("max")?;
            let message = body.required("message")?;
            let check = VariableDistanceCheck::new(max, message).with_rules(distance::measures_time);
            Ok(BuiltCheck::Unit(Box::new(check)))
        }),
    );
    checks.insert(
        "swift-unsafe-public-function".to_owned(),
        CheckFactory::new(|body| {
            let message = body.required("message")?;
            Ok(BuiltCheck::Unit(Box::new(UnsafePublicFunction { message })))
        }),
    );
    checks.insert(
        "swift-unused-enumerated".to_owned(),
        CheckFactory::new(|body| {
            let message = body.required("message")?;
            Ok(BuiltCheck::Unit(Box::new(UnusedEnumerated { message })))
        }),
    );
    checks.insert(
        "swift-weak-random".to_owned(),
        CheckFactory::new(|body| {
            let message = body.required("message")?;
            Ok(BuiltCheck::Unit(Box::new(WeakRandom { message })))
        }),
    );
    checks.insert(
        "swift-deployment-target".to_owned(),
        CheckFactory::new(|body| {
            let message = body.required("message")?;
            let mut targets = BTreeMap::new();
            for platform in ["iOS", "macOS", "tvOS", "watchOS"] {
                let key = format!("{}-deployment-target", platform.to_lowercase());
                if let Some(value) = body.string(&key)? {
                    targets.insert(platform.to_owned(), value);
                }
            }
            Ok(BuiltCheck::Unit(Box::new(DeploymentTarget {
                message,
                targets,
            })))
        }),
    );
}

/// The checks that read what the file declares the receiver of a call or a comparison to be.
fn register_receiver_checks(checks: &mut BTreeMap<String, CheckFactory>) {
    checks.insert(
        "swift-is-disjoint".to_owned(),
        CheckFactory::new(|body| {
            let message = body.required("message")?;
            Ok(BuiltCheck::Unit(Box::new(IsDisjoint { message })))
        }),
    );
    checks.insert(
        "swift-block-based-kvo".to_owned(),
        CheckFactory::new(|body| {
            let message = body.required("message")?;
            Ok(BuiltCheck::Unit(Box::new(BlockBasedKvo { message })))
        }),
    );
    checks.insert(
        "swift-array-init".to_owned(),
        CheckFactory::new(|body| {
            let message = body.required("message")?;
            Ok(BuiltCheck::Unit(Box::new(ArrayInit { message })))
        }),
    );
    checks.insert(
        "swift-empty-collection-literal".to_owned(),
        CheckFactory::new(|body| {
            let message = body.required("message")?;
            Ok(BuiltCheck::Unit(Box::new(EmptyCollectionLiteral { message })))
        }),
    );
    checks.insert(
        "swift-notification-center-detachment".to_owned(),
        CheckFactory::new(|body| {
            let message = body.required("message")?;
            Ok(BuiltCheck::Unit(Box::new(NotificationCenterDetachment { message })))
        }),
    );
}

/// Every provider a run over Swift files registers: the shared checks, then the Swift ones.
#[must_use]
pub fn swift_providers(parse: ParseFragment) -> Vec<Box<dyn CheckProvider>> {
    vec![Box::new(CoreCheckProvider), Box::new(SwiftCheckProvider { parse }), Box::new(taint::swift_taint_provider())]
}
