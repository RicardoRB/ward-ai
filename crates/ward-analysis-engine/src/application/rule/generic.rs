//! The generic check `forbidden-node`, built from a rule body.
use super::body::{BodyError, RuleBody};
use crate::domain::check::{
    AncestorFilter, Condition, ContextMessage, Shape, ForbiddenNodeCheck, Implicit, ModifierTable, Narrowing, NodeFilter, Position, ScopeFilter,
    Sources,
};
use crate::domain::regex::JavaRegex;
use ward_analysis_api::domain::ir::Certainty;

/// The id of the check.
pub const FORBIDDEN_NODE: &str = "forbidden-node";

/// The keys every generic kind accepts: the node kinds, the shared filters and the message.
const SHARED: [&str; 9] = [
    "check",
    "certainty",
    "kinds",
    "message",
    "modifiers",
    "not-modifiers",
    "inside",
    "not-inside",
    "sources",
];

/// The parameters `forbidden-node` accepts besides the shared keys.
const PARAMETERS: [&str; 51] = [
    "message-inside-kinds",
    "message-inside",
    "without-directive-lines",
    "high-shape",
    "every-ancestor-shape",
    "every-ancestor-not-shape",
    "shape",
    "not-shape",
    "not-parent-shape",
    "not-previous-shape",
    "previous-shape",
    "previous-skip-shape",
    "scope-shape",
    "not-scope-shape",
    "scope-binding-shape",
    "scope-declaration-shape",
    "scope-shape-for",
    "scope-kinds",
    "text",
    "not-line-start-token",
    "not-line-end-token",
    "with-child",
    "without-child",
    "parent",
    "parent-path",
    "parent-text",
    "not-parent-path",
    "not-root-text",
    "not-parent-text",
    "not-scope-text",
    "scope-text",
    "ancestor-kinds",
    "not-ancestor-text",
    "spaced-text",
    "last-in",
    "not-previous-text",
    "previous-of",
    "not-next-token",
    "not-next-shape",
    "next-of",
    "every-ancestor-kinds",
    "every-ancestor-text",
    "implicit-ancestor-in",
    "implicit-ancestor-text",
    "parent-shape",
    "ancestor-shape",
    "not-ancestor-shape",
    "not-root-shape",
    "report-shape",
    "report-from",
    "not-descendant-shape",
];

/// Builds the `forbidden-node` check of `body`, reading modifier names through `table`.
///
/// # Errors
/// Fails when the body has a parameter the check does not accept, or a parameter is unusable.
pub fn forbidden_node(
    body: &RuleBody,
    table: ModifierTable,
) -> Result<ForbiddenNodeCheck, BodyError> {
    let mut unknown: Vec<&str> = body
        .keys()
        .filter(|key| !SHARED.contains(key) && !PARAMETERS.contains(key))
        .collect();
    unknown.sort_unstable();
    if !unknown.is_empty() {
        return Err(BodyError::Configuration(
            crate::domain::rule::RuleConfigurationError::new(format!(
                "check '{FORBIDDEN_NODE}' does not accept {}",
                unknown.join(", ")
            )),
        ));
    }
    let certainty = body.string_or("certainty", "high")?;
    let certainty = Certainty::by_key(&certainty)
        .ok_or_else(|| BodyError::Invalid(format!("certainty must be high or low, not {certainty}")))?;
    Ok(ForbiddenNodeCheck::new(
        filter(body, table)?,
        condition(body)?,
        body.required("message")?,
    )
    .with_certainty(certainty)
    .with_context_message(context_message(body)?))
}

pub fn filter(body: &RuleBody, table: ModifierTable) -> Result<NodeFilter, BodyError> {
    let sources = Sources::parse(&body.string_or("sources", "all")?).map_err(BodyError::Invalid)?;
    let narrowing = Narrowing {
        modifiers: body.optional_strings("modifiers")?,
        not_modifiers: body.optional_strings("not-modifiers")?,
        inside: body.optional_strings("inside")?,
        not_inside: body.optional_strings("not-inside")?,
    };
    Ok(NodeFilter::new(
        body.optional_strings("kinds")?,
        table,
        narrowing,
        sources,
    ))
}

pub(super) fn regex(body: &RuleBody, key: &str) -> Result<Option<JavaRegex>, BodyError> {
    body.string(key)?
        .map(|pattern| {
            JavaRegex::new(&pattern).map_err(|error| BodyError::Invalid(error.to_string()))
        })
        .transpose()
}

/// A scope pattern keeps `%name%`; it is checked once with a stand-in name.
fn scope(body: &RuleBody, key: &str) -> Result<String, BodyError> {
    let pattern = body.string_or(key, "")?;
    JavaRegex::new(&pattern.replace("%name%", "\\Qx\\E"))
        .map_err(|error| BodyError::Invalid(error.to_string()))?;
    Ok(pattern)
}

fn condition(body: &RuleBody) -> Result<Condition, BodyError> {
    Ok(Condition {
        shapes: shapes(body, "shape")?,
        high_shapes: shapes(body, "high-shape")?,
        not_shapes: shapes(body, "not-shape")?,
        not_parent_shapes: shapes(body, "not-parent-shape")?,
        not_descendant_shapes: shapes(body, "not-descendant-shape")?,
        text: regex(body, "text")?,
        not_line_start_token: regex(body, "not-line-start-token")?,
        not_line_end_token: regex(body, "not-line-end-token")?,
        with_child: body.optional_strings("with-child")?,
        without_child: body.optional_strings("without-child")?,
        parent: body.optional_strings("parent")?,
        path: body.string_or("parent-path", "")?,
        parent_text: regex(body, "parent-text")?,
        not_path: body.string_or("not-parent-path", "")?,
        not_root_text: regex(body, "not-root-text")?,
        not_parent_text: regex(body, "not-parent-text")?,
        scope: scope_filter(body)?,
        ancestor: ancestor_filter(body)?,
        position: position(body)?,
        parent_shapes: shapes(body, "parent-shape")?,
        not_root_shapes: shapes(body, "not-root-shape")?,
        report_shapes: shapes(body, "report-shape")?,
        report_from_parent: report_from_parent(body)?,
        without_directive_lines: body.string_or("without-directive-lines", "false")? == "true",
    })
}

fn scope_filter(body: &RuleBody) -> Result<ScopeFilter, BodyError> {
    Ok(ScopeFilter {
        shapes: shapes(body, "scope-shape")?,
        not_shapes: shapes(body, "not-scope-shape")?,
        binding_shapes: shapes(body, "scope-binding-shape")?,
        declaring_shapes: shapes(body, "scope-declaration-shape")?,
        shape_for: body.optional_strings("scope-shape-for")?,
        kinds: body.optional_strings("scope-kinds")?,
        not_text: scope(body, "not-scope-text")?,
        text: scope(body, "scope-text")?,
    })
}

fn ancestor_filter(body: &RuleBody) -> Result<AncestorFilter, BodyError> {
    Ok(AncestorFilter {
        kinds: body.optional_strings("ancestor-kinds")?,
        not_text: regex(body, "not-ancestor-text")?,
        shapes: shapes(body, "ancestor-shape")?,
        not_shapes: shapes(body, "not-ancestor-shape")?,
    })
}

/// `report-from` is `node` (the default) or `parent`: where `report-shape` starts its search.
fn report_from_parent(body: &RuleBody) -> Result<bool, BodyError> {
    match body.string_or("report-from", "node")?.as_str() {
        "node" => Ok(false),
        "parent" => Ok(true),
        other => Err(BodyError::Invalid(format!("report-from must be node or parent, not {other}"))),
    }
}

pub(super) fn position(body: &RuleBody) -> Result<Position, BodyError> {
    Ok(Position {
        spaced_text: regex(body, "spaced-text")?,
        last_in: body.string_or("last-in", "")?,
        not_previous_text: regex(body, "not-previous-text")?,
        previous_of: body.string_or("previous-of", "")?,
        not_previous_shapes: shapes(body, "not-previous-shape")?,
        previous_shapes: shapes(body, "previous-shape")?,
        previous_skip_shapes: shapes(body, "previous-skip-shape")?,
        next_of: body.string_or("next-of", "")?,
        not_next_tokens: body.optional_strings("not-next-token")?,
        not_next_shapes: shapes(body, "not-next-shape")?,
        every_ancestor_kinds: body.optional_strings("every-ancestor-kinds")?,
        every_ancestor_text: regex(body, "every-ancestor-text")?,
        every_ancestor_shapes: shapes(body, "every-ancestor-shape")?,
        every_ancestor_not_shapes: shapes(body, "every-ancestor-not-shape")?,
        implicit: implicit(body)?,
    })
}

fn implicit(body: &RuleBody) -> Result<Option<Implicit>, BodyError> {
    let Some(text) = regex(body, "implicit-ancestor-text")? else {
        return Ok(None);
    };
    Ok(Some(Implicit {
        in_kind: body.required("implicit-ancestor-in")?,
        text,
    }))
}

pub(super) fn shapes(body: &RuleBody, key: &str) -> Result<Vec<Shape>, BodyError> {
    body.optional_strings(key)?
        .iter()
        .map(|text| body.patterns().map_or_else(|| Shape::parse(text), |patterns| Shape::parse_sharing(text, patterns)).map_err(BodyError::Invalid))
        .collect()
}

/// `message-inside` is the message of a node that has an ancestor of the `message-inside-kinds`.
fn context_message(body: &RuleBody) -> Result<Option<ContextMessage>, BodyError> {
    let kinds = body.optional_strings("message-inside-kinds")?;
    Ok(body.string("message-inside")?.map(|message| ContextMessage { kinds, message }))
}
