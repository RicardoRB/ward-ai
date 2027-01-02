//! The Java checks ported from the declaration and exposure families.
use super::typed::built;
use crate::domain::checks::dates::always_throws;
use crate::domain::checks::annotations::annotation_structure::{self, Criteria as AnnotationCriteria};
use crate::domain::checks::metrics::class_coupling::{self, Counting, Coupling};
use crate::domain::checks::resources::close_resource::{self, Resources};
use crate::domain::checks::inheritance::constructor_calls::{self, Scanned};
use crate::domain::checks::imports::custom_import_order::{self, Rules};
use crate::domain::checks::metrics::data_class;
use crate::domain::checks::declarations::declaration_facts::Declared;
use crate::domain::checks::shapes::enclosing_method::{self, Criteria as EnclosingCriteria};
use crate::domain::checks::equality::equals_inheritance::{self, Mode};
use crate::domain::checks::fields::exposed_state::{self, Criteria, Exposure};
use crate::domain::checks::metrics::god_class;
use crate::domain::checks::imports::import_control;
use crate::domain::checks::imports::import_order::{self, Order};
use crate::domain::checks::concurrency::inconsistent_sync;
use crate::domain::checks::inheritance::inherited_signature::{self, Mode as SignatureMode};
use crate::domain::checks::classes::inner_class_use;
use crate::domain::checks::classes::private_outer_access;
use crate::domain::checks::numbers::int_limit_comparison;
use crate::domain::checks::numbers::integer_arithmetic::{self, Mode as ArithmeticMode};
use crate::domain::checks::nullness::known_null::{self, Mode as NullMode};
use crate::domain::checks::metrics::law_of_demeter::LawOfDemeterCheck;
use crate::domain::checks::strings::literal_argument::{self, Mode as LiteralMode};
use crate::domain::checks::equality::related_types::{self, Comparison, Pair};
use crate::domain::checks::finder_checks::{FindCheck, TypedCheck, TypedHitCheck};
use std::collections::BTreeMap;
use ward_analysis_engine::application::rule::{BodyError, BuiltCheck, CheckFactory, RuleBody};
use ward_analysis_engine::domain::regex::JavaRegex;

/// The distance a value may be away unless the project says otherwise.
const DEMETER_LIMIT: usize = 2;

pub(super) fn checks() -> BTreeMap<String, CheckFactory> {
    BTreeMap::from([
        ("exposed-state".to_owned(), CheckFactory::new(exposed_state)),
        (
            "equals-inheritance".to_owned(),
            CheckFactory::new(equals_inheritance),
        ),
        ("related-types".to_owned(), CheckFactory::new(related_types)),
        (
            "inner-class-use".to_owned(),
            CheckFactory::new(inner_class_use),
        ),
        (
            "private-outer-access".to_owned(),
            CheckFactory::new(private_outer_access),
        ),
        (
            "inherited-signature".to_owned(),
            CheckFactory::new(inherited_signature),
        ),
        (
            "enclosing-method".to_owned(),
            CheckFactory::new(enclosing_method),
        ),
        (
            "constructor-calls-overridable-method".to_owned(),
            CheckFactory::new(constructor_calls),
        ),
        (
            "invalid-literal-argument".to_owned(),
            CheckFactory::new(literal_argument),
        ),
        (
            "integer-arithmetic".to_owned(),
            CheckFactory::new(integer_arithmetic),
        ),
        ("known-null".to_owned(), CheckFactory::new(known_null)),
        (
            "class-coupling".to_owned(),
            CheckFactory::new(class_coupling),
        ),
        (
            "int-limit-comparison".to_owned(),
            CheckFactory::new(int_limit_comparison),
        ),
        ("data-class".to_owned(), CheckFactory::new(data_class)),
        ("god-class".to_owned(), CheckFactory::new(god_class)),
        ("import-order".to_owned(), CheckFactory::new(import_order)),
        (
            "import-control".to_owned(),
            CheckFactory::new(import_control),
        ),
        (
            "always-throws".to_owned(),
            CheckFactory::new(always_throws),
        ),
        (
            "inconsistent-sync".to_owned(),
            CheckFactory::new(inconsistent_sync),
        ),
        (
            "law-of-demeter".to_owned(),
            CheckFactory::new(law_of_demeter),
        ),
        (
            "custom-import-order".to_owned(),
            CheckFactory::new(custom_import_order),
        ),
        (
            "close-resource".to_owned(),
            CheckFactory::new(close_resource),
        ),
        (
            "declaration-facts".to_owned(),
            CheckFactory::new(declaration_facts),
        ),
        (
            "annotation-structure".to_owned(),
            CheckFactory::new(annotation_structure),
        ),
    ])
}

fn required_pattern(body: &RuleBody, key: &str) -> Result<JavaRegex, BodyError> {
    compiled(key, &body.required(key)?)
}

fn compiled(key: &str, source: &str) -> Result<JavaRegex, BodyError> {
    JavaRegex::new(source).map_err(|error| BodyError::Invalid(format!("{key}: {}", error.reason())))
}

fn optional_pattern(body: &RuleBody, key: &str) -> Result<Option<JavaRegex>, BodyError> {
    let source = body.string_or(key, "")?;
    if source.is_empty() {
        return Ok(None);
    }
    compiled(key, &source).map(Some)
}

fn annotation_structure(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    let class_has = body
        .optional_strings("class-has")?
        .iter()
        .map(|source| compiled("class-has", source))
        .collect::<Result<Vec<_>, _>>()?;
    let most = if body.contains("most") {
        Some(body.integer("most")?)
    } else {
        None
    };
    let criteria = AnnotationCriteria {
        types: body.optional_strings("types")?.into_iter().collect(),
        class_has,
        class_lacks: optional_pattern(body, "class-lacks")?,
        enclosing: body.boolean_or("enclosing", false)?,
        inherited: body.boolean_or("inherited", false)?,
        members: optional_pattern(body, "members")?,
        member_kind: body.string_or("member-kind", "")?,
        least: body.integer_or("least", 0)?,
        most,
        report_members: body.boolean_or("report-members", false)?,
    };
    built(body, annotation_structure::annotation_structure(criteria))
}

fn exposed_state(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    let criteria = Criteria {
        exposure: if body.boolean_or("store", false)? {
            Exposure::Stored
        } else {
            Exposure::Returned
        },
        static_fields: body.boolean_or("static", false)?,
        buffers: body.boolean_or("buffers", false)?,
        types: required_pattern(body, "types")?.into(),
        public_static_method: body.boolean_or("public-static-method", false)?,
    };
    built(body, exposed_state::exposed_state(criteria))
}

fn declaration_facts(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    let declared = Declared::named(&body.required("test")?)
        .ok_or_else(|| BodyError::Invalid("unknown declaration test".to_owned()))?;
    let check = TypedCheck::new(
        body.required("message")?,
        declared.need(),
        declared.finder(),
    );
    Ok(BuiltCheck::Unit(Box::new(check)))
}

fn close_resource(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    let types = body.optional_strings("types")?;
    let resources = Resources {
        types: if types.is_empty() {
            ["java.lang.AutoCloseable".to_owned()].into()
        } else {
            types
        },
        ignored: body.optional_strings("ignored")?,
        created_here: body.boolean_or("created-here", false)?,
        exception_path: body.boolean_or("exception-path", false)?,
    };
    let check = TypedHitCheck::new(
        body.required("message")?,
        close_resource::need(),
        close_resource::close_resource(resources),
    );
    Ok(BuiltCheck::Unit(Box::new(check)))
}

fn equals_inheritance(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    let mode = Mode::named(&body.required("mode")?)
        .ok_or_else(|| BodyError::Invalid("unknown equals-inheritance mode".to_owned()))?;
    let check = TypedCheck::new(
        body.required("message")?,
        equals_inheritance::need(),
        equals_inheritance::equals_inheritance(mode),
    );
    Ok(BuiltCheck::Unit(Box::new(check)))
}

fn related_types(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    let comparison = Comparison::named(&body.required("comparison")?)
        .ok_or_else(|| BodyError::Invalid("unknown comparison".to_owned()))?;
    let pair = Pair::named(&body.required("pair")?)
        .ok_or_else(|| BodyError::Invalid("unknown pair".to_owned()))?;
    let check = TypedCheck::new(
        body.required("message")?,
        related_types::need(),
        related_types::related_types(comparison, pair),
    );
    Ok(BuiltCheck::Unit(Box::new(check)))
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

fn inherited_signature(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    let mode = SignatureMode::named(&body.required("mode")?)
        .ok_or_else(|| BodyError::Invalid("unknown inherited-signature mode".to_owned()))?;
    let check = TypedCheck::new(
        body.required("message")?,
        mode.need(),
        inherited_signature::inherited_signature(mode),
    );
    Ok(BuiltCheck::Unit(Box::new(check)))
}

fn enclosing_method(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    let child = body.string_or("child", "")?;
    let criteria = EnclosingCriteria {
        kinds: body.optional_strings("kinds")?,
        text: optional_pattern(body, "text")?,
        methods: body.optional_strings("methods")?,
        annotation: optional_pattern(body, "annotation")?,
        child: (!child.is_empty()).then_some(child),
        outside_throw: body.boolean_or("outside-throw", false)?,
    };
    built(body, enclosing_method::enclosing_method(criteria))
}

fn constructor_calls(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    let scanned = Scanned {
        methods: body.optional_strings("methods")?,
        parameter_types: body.optional_strings("parameter-types")?,
    };
    let find = constructor_calls::constructor_calls_overridable_method(scanned);
    built(body, find)
}

fn literal_argument(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    let mode = LiteralMode::named(&body.required("mode")?)
        .ok_or_else(|| BodyError::Invalid("unknown literal mode".to_owned()))?;
    let find = literal_argument::literal_argument(mode, &body.required("call")?)
        .map_err(BodyError::Invalid)?;
    built(body, find)
}

fn integer_arithmetic(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    let mode = ArithmeticMode::named(&body.required("mode")?)
        .ok_or_else(|| BodyError::Invalid("unknown integer-arithmetic mode".to_owned()))?;
    let check = TypedCheck::new(
        body.required("message")?,
        integer_arithmetic::need(),
        integer_arithmetic::integer_arithmetic(mode),
    );
    Ok(BuiltCheck::Unit(Box::new(check)))
}

fn known_null(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    let mode = NullMode::named(&body.required("mode")?)
        .ok_or_else(|| BodyError::Invalid("unknown known-null mode".to_owned()))?;
    built(body, known_null::known_null(mode))
}

fn class_coupling(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    let counting = Counting::named(&body.string_or("count", "references")?)
        .ok_or_else(|| BodyError::Invalid("unknown count".to_owned()))?;
    let max = body.integer("max")?;
    let coupling = Coupling {
        counting,
        type_kinds: body.optional_strings("types")?,
        excluded: body.optional_strings("excluded-classes")?,
        max,
    };
    let message = body.required("message")?.replace("{max}", &max.to_string());
    let find = class_coupling::class_coupling(coupling);
    Ok(BuiltCheck::Unit(Box::new(FindCheck::new(message, find))))
}

fn int_limit_comparison(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    built(body, int_limit_comparison::int_limit_comparison())
}

fn data_class(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    built(body, data_class::data_class())
}

fn god_class(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    let check = TypedHitCheck::new(
        body.required("message")?,
        god_class::need(),
        god_class::god_class(),
    );
    Ok(BuiltCheck::Unit(Box::new(check)))
}

fn import_order(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    let order = Order {
        groups: if body.contains("groups") {
            body.string_list("groups")?
        } else {
            Vec::new()
        },
        ordered: body.boolean_or("ordered", true)?,
        separated: body.boolean_or("separated", false)?,
        case_sensitive: body.boolean_or("case-sensitive", true)?,
    };
    built(
        body,
        import_order::import_order(&order).map_err(BodyError::Invalid)?,
    )
}

fn import_control(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    let rules = if body.contains("rules") {
        body.string_list("rules")?
    } else {
        Vec::new()
    };
    let find = import_control::import_control(&rules, &body.required("path")?)
        .map_err(BodyError::Invalid)?;
    built(body, find)
}

fn custom_import_order(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    let rules = Rules {
        order: body.required("custom-import-order-rules")?,
        special: body.required("special-imports-regexp")?,
        standard: body.required("standard-package-regexp")?,
        third_party: body.required("third-party-package-regexp")?,
        sort_alphabetically: body.boolean_or("sort-imports-in-group-alphabetically", false)?,
        separate_lines: body.boolean_or("separate-line-between-groups", true)?,
    };
    built(
        body,
        custom_import_order::custom_import_order(&rules).map_err(BodyError::Invalid)?,
    )
}

fn law_of_demeter(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    let sources = if body.contains("trusted-types") {
        body.string_list("trusted-types")?
    } else {
        Vec::new()
    };
    let trusted = sources
        .iter()
        .map(|source| {
            JavaRegex::new(source)
                .map_err(|error| BodyError::Invalid(format!("trusted-types: {}", error.reason())))
        })
        .collect::<Result<Vec<_>, _>>()?;
    let limit = body.integer_or("limit", DEMETER_LIMIT)?;
    if limit == 0 {
        return Err(BodyError::Invalid("limit: must be at least 1".to_owned()));
    }
    let check = LawOfDemeterCheck::new(body.required("message")?, limit, trusted);
    Ok(BuiltCheck::Unit(Box::new(check)))
}

fn inconsistent_sync(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    built(body, inconsistent_sync::inconsistent_sync())
}

fn always_throws(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    let check = TypedHitCheck::new(
        body.required("message")?,
        always_throws::need(),
        always_throws::always_throws(),
    );
    Ok(BuiltCheck::Unit(Box::new(check)))
}
