//! Builds the Kotlin checks of detekt's empty-blocks, complexity and naming sets from their rule
//! bodies.
use crate::domain::checks::kotlin::declarations::blocks::{
    KotlinEmptyBlockCheck, KotlinEmptyConstructorCheck, KotlinEmptyWhenCheck,
};
use crate::domain::checks::kotlin::declarations::files::{
    KotlinMatchingDeclarationNameCheck, KotlinPackageDirectoryCheck,
};
use crate::domain::checks::kotlin::declarations::names::{
    KotlinFunctionNameCheck, KotlinMemberNameCheck, KotlinObjectPropertyCheck,
    KotlinPropertyNameCheck,
};
use crate::domain::checks::kotlin::declarations::structure::{
    FunctionCountPolicy, KotlinClassLinesCheck, KotlinComplexConditionCheck,
    KotlinFunctionCountCheck, KotlinNestingDepthCheck,
};
use std::collections::BTreeMap;
use ward_analysis_engine::application::rule::{BodyError, BuiltCheck, CheckFactory, RuleBody};
use ward_analysis_engine::domain::check::RuleCheck;
use ward_analysis_engine::domain::regex::JavaRegex;

const MESSAGE: &str = "message";
const KINDS: &str = "kinds";
const MAX: &str = "max";
const IGNORE_OVERRIDDEN: &str = "ignore-overridden";

type Build = fn(&RuleBody) -> Result<BuiltCheck, BodyError>;

/// The checks of this family, by name.
pub(crate) fn checks() -> BTreeMap<String, CheckFactory> {
    let all: [(&str, Build); 14] = [
        ("kotlin-empty-block", empty_block),
        ("kotlin-function-name", function_name),
        ("kotlin-complex-condition", complex_condition),
        ("kotlin-package-directory", package_directory),
        ("kotlin-file-name", file_name),
        ("kotlin-member-name", member_name),
        ("kotlin-class-lines", class_lines),
        ("kotlin-nesting-depth", nesting_depth),
        ("kotlin-function-count", function_count),
        ("kotlin-empty-when", |body| {
            unit(KotlinEmptyWhenCheck {
                message: body.required(MESSAGE)?,
            })
        }),
        ("kotlin-empty-constructor", |body| {
            unit(KotlinEmptyConstructorCheck {
                message: body.required(MESSAGE)?,
            })
        }),
        ("kotlin-object-property", object_property),
        ("kotlin-property-name", property_name),
        ("kotlin-field-name", field_name),
    ];
    all.into_iter()
        .map(|(name, build)| (name.to_owned(), CheckFactory::new(build)))
        .collect()
}

fn unit(check: impl RuleCheck + 'static) -> Result<BuiltCheck, BodyError> {
    Ok(BuiltCheck::Unit(Box::new(check)))
}

fn pattern(body: &RuleBody, key: &str) -> Result<JavaRegex, BodyError> {
    let text = body.required(key)?;
    JavaRegex::new(&text).map_err(|error| BodyError::Invalid(format!("{key}: {}", error.reason())))
}

fn empty_block(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    unit(KotlinEmptyBlockCheck {
        kinds: body.strings(KINDS)?,
        after: body.string_or("after", "")?,
        message: body.required(MESSAGE)?,
    })
}

fn function_name(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    unit(KotlinFunctionNameCheck {
        pattern: pattern(body, "pattern")?,
        message: body.required(MESSAGE)?,
    })
}

fn complex_condition(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    unit(KotlinComplexConditionCheck {
        kinds: body.strings(KINDS)?,
        threshold: body.integer("threshold")?,
        message: body.required(MESSAGE)?,
    })
}

fn package_directory(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    unit(KotlinPackageDirectoryCheck {
        root_package: body.string_or("root-package", "")?,
        require_root: body.boolean_or("require-root-in-declaration", false)?,
    })
}

fn file_name(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    unit(KotlinMatchingDeclarationNameCheck {
        must_be_first: body.boolean_or("must-be-first", true)?,
        message: body.required(MESSAGE)?,
    })
}

fn member_name(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    unit(KotlinMemberNameCheck {
        ignore_overridden: body.boolean_or(IGNORE_OVERRIDDEN, true)?,
        message: body.required(MESSAGE)?,
    })
}

fn class_lines(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    unit(KotlinClassLinesCheck {
        kinds: body.strings(KINDS)?,
        max: body.integer(MAX)?,
        message: body.required(MESSAGE)?,
    })
}

fn nesting_depth(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    unit(KotlinNestingDepthCheck {
        max: body.integer(MAX)?,
        message: body.required(MESSAGE)?,
    })
}

fn function_count(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    let policy = FunctionCountPolicy {
        files: body.integer("threshold-in-files")?,
        classes: body.integer("threshold-in-classes")?,
        interfaces: body.integer("threshold-in-interfaces")?,
        objects: body.integer("threshold-in-objects")?,
        enums: body.integer("threshold-in-enums")?,
        ignore_private: body.boolean_or("ignore-private", false)?,
        ignore_overridden: body.boolean_or(IGNORE_OVERRIDDEN, false)?,
        ignore_deprecated: body.boolean_or("ignore-deprecated", false)?,
    };
    unit(KotlinFunctionCountCheck {
        policy,
        message: body.required(MESSAGE)?,
    })
}

fn object_property(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    unit(KotlinObjectPropertyCheck {
        constant: pattern(body, "constant-pattern")?,
        property: pattern(body, "property-pattern")?,
        private: pattern(body, "private-property-pattern")?,
        message: body.required(MESSAGE)?,
    })
}

fn property_name(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    property_name_check(body, false)
}

/// The `property-name` check over the properties of files, classes and objects only.
fn field_name(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    property_name_check(body, true)
}

fn property_name_check(body: &RuleBody, members_only: bool) -> Result<BuiltCheck, BodyError> {
    unit(KotlinPropertyNameCheck {
        pattern: pattern(body, "pattern")?,
        message: body.required(MESSAGE)?,
        members_only,
    })
}
