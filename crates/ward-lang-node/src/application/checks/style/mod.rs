//! The factories of the style checks.

mod decorated;

use crate::domain::checks::style::{
    ArrowCallbackCheck, CommentTextCheck, ConfusingVoidTypeCheck, ImplicitAnyLetCheck,
    IllegalTagCheck, JavadocAlignCheck, JavadocEndDelimiterCheck, JavadocMethodCheck, LinkFirstOccurrenceCheck,
    MisplacedTagsCheck, MissingMemberDocCheck, TagContinuationCheck, Target, ThrowsOrderCheck, TypeParametersCheck, JavadocParamOrderCheck, JavadocPositionCheck,
    MemberPropertyCheck,
    MisleadingInstantiatorCheck, MissingJavadocTypeCheck, ShellOptionCheck, VoidTypeReturnCheck,
};
use std::collections::BTreeMap;
use ward_analysis_engine::application::rule::{BodyError, BuiltCheck, CheckFactory, RuleBody};
use ward_analysis_engine::domain::check::RuleCheck;
use ward_analysis_engine::domain::regex::JavaRegex;

/// How many spaces a continuation line of a tag is indented by when the rule sets none.
const DEFAULT_TAG_CONTINUATION_OFFSET: usize = 4;

/// A factory of a check whose only parameter is its message.
fn message_only<C: RuleCheck + 'static>(build: fn(String) -> C) -> CheckFactory {
    CheckFactory::new(move |body: &RuleBody| {
        Ok(BuiltCheck::Unit(Box::new(build(body.required("message")?))))
    })
}

fn javadoc_position(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    Ok(BuiltCheck::Unit(Box::new(JavadocPositionCheck::new(
        body.required("message")?,
        body.boolean_or("low-outside-body", false)?,
    ))))
}

/// A compiled pattern, or the configuration error that names its key.
pub(super) fn regex(key: &str, pattern: &str) -> Result<JavaRegex, BodyError> {
    JavaRegex::new(pattern)
        .map_err(|error| BodyError::Invalid(format!("{key}: {}", error.reason())))
}

fn javadoc_method(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    Ok(BuiltCheck::Unit(Box::new(JavadocMethodCheck::new(
        body.boolean_or("allow-missing-param-tags", false)?,
        body.boolean_or("allow-missing-return-tag", false)?,
        body.required("message")?,
    ))))
}

fn missing_javadoc_type(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    let public_only = body.string("required")?.as_deref() == Some("public");
    Ok(BuiltCheck::Unit(Box::new(MissingJavadocTypeCheck::new(
        public_only,
        body.required("message")?,
    ))))
}

fn target(body: &RuleBody) -> Result<Target, BodyError> {
    match body.required("target")?.as_str() {
        "field" => Ok(Target::Field),
        "type" => Ok(Target::Type),
        "callable" => Ok(Target::Callable),
        other => Err(BodyError::Invalid(format!("target: unknown target {other}"))),
    }
}

fn misplaced_tags(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    Ok(BuiltCheck::Unit(Box::new(MisplacedTagsCheck::new(target(body)?, body.required("message")?))))
}

fn missing_member_doc(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    Ok(BuiltCheck::Unit(Box::new(MissingMemberDocCheck::new(target(body)?, body.required("message")?))))
}

fn tag_continuation(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    Ok(BuiltCheck::Unit(Box::new(TagContinuationCheck::new(
        body.integer_or("offset", DEFAULT_TAG_CONTINUATION_OFFSET)?,
        body.required("message")?,
    ))))
}

fn arrow_callback(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    Ok(BuiltCheck::Unit(Box::new(ArrowCallbackCheck::new(
        body.boolean_or("allow-named-functions", false)?,
        body.boolean_or("allow-unbound-this", true)?,
        body.required("message")?,
    ))))
}

fn member_property(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    Ok(BuiltCheck::Unit(Box::new(MemberPropertyCheck::new(
        body.strings("kinds")?,
        regex("text", &body.required("text")?)?,
        body.required("message")?,
    ))))
}

/// The checks of this family by name.
pub(super) fn checks() -> BTreeMap<String, CheckFactory> {
    let mut checks = BTreeMap::from([
        (
            "node-javadoc-align".to_owned(),
            message_only(JavadocAlignCheck::new),
        ),
        (
            "node-javadoc-position".to_owned(),
            CheckFactory::new(javadoc_position),
        ),
        (
            "node-javadoc-end-delimiter".to_owned(),
            message_only(JavadocEndDelimiterCheck::new),
        ),
        (
            "node-javadoc-tag-continuation".to_owned(),
            CheckFactory::new(tag_continuation),
        ),
        (
            "node-javadoc-throws-order".to_owned(),
            message_only(ThrowsOrderCheck::new),
        ),
        (
            "node-illegal-javadoc-tag".to_owned(),
            message_only(IllegalTagCheck::new),
        ),
        (
            "node-javadoc-link-first-occurrence".to_owned(),
            message_only(LinkFirstOccurrenceCheck::new),
        ),
        (
            "node-javadoc-misplaced-tags".to_owned(),
            CheckFactory::new(misplaced_tags),
        ),
        (
            "node-javadoc-type-parameters".to_owned(),
            message_only(TypeParametersCheck::new),
        ),
        (
            "node-missing-javadoc-member".to_owned(),
            CheckFactory::new(missing_member_doc),
        ),
        (
            "node-javadoc-param-order".to_owned(),
            message_only(JavadocParamOrderCheck::new),
        ),
        (
            "node-javadoc-method".to_owned(),
            CheckFactory::new(javadoc_method),
        ),
        (
            "node-missing-javadoc-type".to_owned(),
            CheckFactory::new(missing_javadoc_type),
        ),
        (
            "node-arrow-callback".to_owned(),
            CheckFactory::new(arrow_callback),
        ),
        (
            "node-member-property".to_owned(),
            CheckFactory::new(member_property),
        ),
        (
            "node-comment-text".to_owned(),
            message_only(CommentTextCheck::new),
        ),
        (
            "node-void-type-return".to_owned(),
            message_only(VoidTypeReturnCheck::new),
        ),
        (
            "node-misleading-instantiator".to_owned(),
            message_only(MisleadingInstantiatorCheck::new),
        ),
        (
            "node-implicit-any-let".to_owned(),
            message_only(ImplicitAnyLetCheck::new),
        ),
        (
            "node-confusing-void-type".to_owned(),
            message_only(ConfusingVoidTypeCheck::new),
        ),
        (
            "node-shell-option".to_owned(),
            message_only(ShellOptionCheck::new),
        ),
    ]);
    checks.extend(decorated::checks());
    checks
}
