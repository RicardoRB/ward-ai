//! The declarative checks that every language shares.
use super::body::{BodyError, RuleBody};
use super::generic::{filter, position, regex, shapes};
use super::registry::{BuiltCheck, CheckFactory, CheckProvider};
use crate::domain::check::{
    CognitiveComplexityCheck, CountCheck, CountPlace, CountedKinds, UnreferencedNameCheck, DepthCheck, DuplicateCheck, ReassignedBindingCheck, UnresolvedNameCheck, IdentifierPatternCheck, GroupBy, LineLengthCheck, LinesCheck, LiteralCheck, ModifierTable, OrderCheck, PrecedingCommentCheck, NameSite, Narrowing, NodeFilter,
    Position, RequiredNodeCheck, Requirement, RuleCheck, Sources, Target, TextMatchCheck, TextRule, UndefinedNameCheck,
    UnreachableCodeCheck, UnusedAssignmentCheck, UnusedBindingCheck,
};
use crate::domain::regex::JavaRegex;
use crate::domain::rule::RuleMatch;
use std::collections::{BTreeMap, BTreeSet};
use ward_analysis_api::domain::ir::{Certainty, SourceUnit, SyntaxNode};

/// The shared checks: the generic kinds a rule body selects with `check = "<kind>"`.
#[derive(Debug, Clone, Copy, Default)]
pub struct CoreCheckProvider;

fn unit(check: impl RuleCheck + 'static) -> BuiltCheck {
    BuiltCheck::Unit(Box::new(check))
}

fn factory(build: fn(&RuleBody, &ModifierTable) -> Result<BuiltCheck, BodyError>) -> CheckFactory {
    CheckFactory::with_modifiers(build)
}

impl CheckProvider for CoreCheckProvider {
    fn name(&self) -> &str {
        "core"
    }

    fn checks(&self) -> BTreeMap<String, CheckFactory> {
        BTreeMap::from([
            ("text-pattern".to_owned(), factory(text_pattern)),
            ("count".to_owned(), factory(count)),
            ("depth".to_owned(), factory(depth)),
            ("identifier-pattern".to_owned(), factory(identifier_pattern)),
            ("undefined-name".to_owned(), factory(undefined_name)),
            ("unused-binding".to_owned(), factory(unused_binding)),
            ("unused-assignment".to_owned(), factory(unused_assignment)),
            ("line-length".to_owned(), factory(line_length)),
            ("lines".to_owned(), factory(lines)),
            ("required-node".to_owned(), factory(required_node)),
            ("literal".to_owned(), factory(literal)),
            ("order".to_owned(), factory(order)),
            ("duplicate".to_owned(), factory(duplicate)),
            ("reassigned-binding".to_owned(), factory(reassigned_binding)),
            ("unresolved-name".to_owned(), factory(unresolved_name)),
            ("preceding-comment".to_owned(), factory(preceding_comment)),
            ("cognitive-complexity".to_owned(), factory(cognitive_complexity)),
            ("unreferenced-name".to_owned(), factory(unreferenced_name)),
            ("unreachable-code".to_owned(), factory(unreachable_code)),
            ("unused-definition".to_owned(), factory(whole_run)),
            ("cyclic-import".to_owned(), factory(whole_run)),
            ("duplicate-code".to_owned(), factory(whole_run)),
        ])
    }
}

/// A check of the whole run (`RuleEngine::run_symbols` and `run_duplicates` read the project): over one unit it
/// finds nothing, so a per-unit run may compile it.
fn whole_run(_body: &RuleBody, _table: &ModifierTable) -> Result<BuiltCheck, BodyError> {
    Ok(unit(WholeRunCheck))
}

struct WholeRunCheck;

impl RuleCheck for WholeRunCheck {
    fn matches(&self, _root: &SyntaxNode, _unit: &SourceUnit) -> Vec<RuleMatch> {
        Vec::new()
    }
}

fn cognitive_complexity(body: &RuleBody, _table: &ModifierTable) -> Result<BuiltCheck, BodyError> {
    Ok(unit(CognitiveComplexityCheck {
        kinds: body.strings("kinds")?,
        structures: CountedKinds {
            kinds: body.strings("structures")?,
            requires_sibling: body.string_map("requires-sibling")?,
            cancelled_by: body.string_map("cancelled-by")?,
            except_first_child: body.string_map("except-first-child")?,
        },
        flat: body.strings("flat")?,
        chaining: body.optional_strings("chaining")?,
        max: body.integer("max")?,
        message: body.required("message")?,
    }))
}

fn unreferenced_name(body: &RuleBody, _table: &ModifierTable) -> Result<BuiltCheck, BodyError> {
    Ok(unit(UnreferencedNameCheck { message: body.required("message")?, kotlin: body.string_or("dialect", "java")? == "kotlin" }))
}

fn unreachable_code(body: &RuleBody, _table: &ModifierTable) -> Result<BuiltCheck, BodyError> {
    Ok(unit(UnreachableCodeCheck::new(
        body.required("message")?,
        regex(body, "exempt")?,
        regex(body, "hoisted")?,
    )))
}

fn line_length(body: &RuleBody, _table: &ModifierTable) -> Result<BuiltCheck, BodyError> {
    let max = body.integer("max")?;
    let ignore = body.string_or("ignore-pattern", "")?;
    Ok(unit(LineLengthCheck {
        max,
        tab_width: body.integer("tab-width")?,
        ignore: JavaRegex::new(&ignore).map_err(|error| BodyError::Invalid(format!("'ignore-pattern': {error}")))?,
        message: body.required("message")?.replace("{max}", &max.to_string()),
    }))
}

fn lines(body: &RuleBody, _table: &ModifierTable) -> Result<BuiltCheck, BodyError> {
    Ok(unit(LinesCheck {
        kinds: body.strings("kinds")?,
        max: body.integer("max")?,
        message: body.required("message")?,
        count_empty: body.boolean_or("count-empty", true)?,
        body_kind: body.string_or("body-kind", "")?,
    }))
}

fn required_node(body: &RuleBody, table: &ModifierTable) -> Result<BuiltCheck, BodyError> {
    let requirement = Requirement {
        child: body.optional_strings("child")?,
        descendant: body.optional_strings("descendant")?,
        skip: body.optional_strings("skip")?,
        sibling: body.optional_strings("sibling")?,
        empty_body: body.optional_strings("empty-body")?,
        exempt_child: body.optional_strings("exempt-child")?,
    };
    if requirement.child.is_empty() && requirement.descendant.is_empty() && requirement.sibling.is_empty() {
        return Err(BodyError::Invalid("a requirement needs a child, descendant or sibling".to_owned()));
    }
    let certainty = body.string_or("certainty", "high")?;
    let certainty = Certainty::by_key(&certainty).ok_or_else(|| BodyError::Invalid(format!("certainty must be high or low, not {certainty}")))?;
    Ok(unit(RequiredNodeCheck { filter: filter(body, table.clone())?, requirement, message: body.required("message")?, certainty }))
}

fn literal(body: &RuleBody, table: &ModifierTable) -> Result<BuiltCheck, BodyError> {
    let max_repeats = if body.contains("max-repeats") { Some(body.integer("max-repeats")?) } else { None };
    Ok(unit(LiteralCheck {
        filter: filter(body, table.clone())?,
        ignore: body.optional_strings("ignore")?,
        ignore_contexts: body.optional_strings("ignore-contexts")?,
        not_enclosing_shapes: shapes(body, "not-enclosing-shape")?,
        not_ancestor_shapes: shapes(body, "not-ancestor-shape")?,
        max_repeats,
        min_length: body.integer_or("min-length", 0)?,
        message: body.required("message")?,
    }))
}

fn order(body: &RuleBody, table: &ModifierTable) -> Result<BuiltCheck, BodyError> {
    let order = if body.contains("order") { body.string_list("order")? } else { Vec::new() };
    let group_by = match body.string("group-by")? {
        Some(name_kind) => Some(GroupBy { name_kind, skip: body.optional_strings("group-skip")? }),
        None => None,
    };
    if order.is_empty() && group_by.is_none() {
        return Err(BodyError::Invalid("an order needs an order list or a group-by".to_owned()));
    }
    Ok(unit(OrderCheck { filter: filter(body, table.clone())?, order, group_by, message: body.required("message")? }))
}

fn duplicate(body: &RuleBody, table: &ModifierTable) -> Result<BuiltCheck, BodyError> {
    Ok(unit(DuplicateCheck::new(filter(body, table.clone())?, body.strings("items")?, body.string("key")?, (body.optional_strings("accessors")?, body.optional_strings("opaque")?), body.required("message")?)))
}

fn reassigned_binding(body: &RuleBody, _table: &ModifierTable) -> Result<BuiltCheck, BodyError> {
    let kinds = body
        .string_list("binding-kinds")?
        .iter()
        .map(|name| ReassignedBindingCheck::kind_named(name).ok_or_else(|| BodyError::Invalid(format!("unknown binding kind '{name}'"))))
        .collect::<Result<BTreeSet<_>, _>>()?;
    Ok(unit(ReassignedBindingCheck::new(kinds, body.required("message")?)))
}

fn unresolved_name(body: &RuleBody, _table: &ModifierTable) -> Result<BuiltCheck, BodyError> {
    Ok(unit(UnresolvedNameCheck::new(body.required("message")?, pattern(body, "names")?)))
}

fn preceding_comment(body: &RuleBody, _table: &ModifierTable) -> Result<BuiltCheck, BodyError> {
    Ok(unit(PrecedingCommentCheck {
        kinds: body.strings("kinds")?,
        modifier_kinds: body.strings("modifiers")?,
        required: body.string("required")?,
        excluded: body.string("excluded")?,
        exempt_annotations: body.optional_strings("exempt-annotations")?.into_iter().chain(body.string("exempt-annotation")?).collect(),
        local_scopes: body.optional_strings("local-scopes")?.into_iter().collect(),
        message: body.required("message")?,
    }))
}

fn pattern(body: &RuleBody, key: &str) -> Result<JavaRegex, BodyError> {
    regex(body, key)?.ok_or_else(|| body.required(key).err().unwrap_or(BodyError::WrongType))
}

fn count_place(body: &RuleBody) -> Result<CountPlace, BodyError> {
    match body.string_or("report-at", "node")?.as_str() {
        "node" => Ok(CountPlace::Node),
        "first-excess" => Ok(CountPlace::FirstExcess),
        _ => Err(BodyError::Invalid("report-at must be node or first-excess".to_owned())),
    }
}

fn count(body: &RuleBody, table: &ModifierTable) -> Result<BuiltCheck, BodyError> {
    let check = CountCheck::new(
        filter(body, table.clone())?,
        body.strings("counted")?,
        body.optional_strings("skip")?,
        body.integer("max")?,
        body.required("message")?,
    );
    Ok(unit(check.placed(count_place(body)?)))
}

fn depth(body: &RuleBody, table: &ModifierTable) -> Result<BuiltCheck, BodyError> {
    let check = DepthCheck::new(
        filter(body, table.clone())?,
        body.optional_strings("reset")?,
        body.integer("max")?,
        body.required("message")?,
    );
    Ok(unit(check.unlimited_at_zero(body.boolean_or("unlimited-at-zero", false)?)))
}

fn undefined_name(body: &RuleBody, _table: &ModifierTable) -> Result<BuiltCheck, BodyError> {
    Ok(unit(UndefinedNameCheck::new(
        body.required("message")?,
        body.optional_strings("environments")?,
    )))
}

fn unused_assignment(body: &RuleBody, _table: &ModifierTable) -> Result<BuiltCheck, BodyError> {
    Ok(unit(UnusedAssignmentCheck::new(body.required("message")?)))
}

fn unused_binding(body: &RuleBody, _table: &ModifierTable) -> Result<BuiltCheck, BodyError> {
    Ok(unit(UnusedBindingCheck::new(body.required("message")?)))
}

fn identifier_pattern(body: &RuleBody, table: &ModifierTable) -> Result<BuiltCheck, BodyError> {
    let name = NameSite {
        kind: body.required("name")?,
        skip: body.optional_strings("skip")?,
        position: position(body)?,
        escape: escape(body)?,
    };
    Ok(unit(IdentifierPatternCheck::new(
        filter(body, table.clone())?,
        name,
        pattern(body, "pattern")?,
        body.required("message")?,
        regex(body, "exempt-attribute")?,
    )
    .without_shapes(shapes(body, "not-shape")?)))
}

/// The one character of the `escape` key, if the body has it.
fn escape(body: &RuleBody) -> Result<Option<char>, BodyError> {
    let Some(written) = body.string("escape")? else {
        return Ok(None);
    };
    let mut characters = written.chars();
    match (characters.next(), characters.next()) {
        (Some(only), None) => Ok(Some(only)),
        _ => Err(BodyError::Invalid("escape must be one character".to_owned())),
    }
}

fn target(value: &str) -> Result<Target, BodyError> {
    match value {
        "lines" => Ok(Target::Lines),
        "code" => Ok(Target::Code),
        "comments" => Ok(Target::Comments),
        "comment-starts" => Ok(Target::CommentStarts),
        "strings" => Ok(Target::Strings),
        "trailing-comments" => Ok(Target::Trailing),
        "filename" => Ok(Target::Filename),
        "header" => Ok(Target::Header),
        _ => Err(BodyError::Invalid(
            "target must be lines, code, comments, comment-starts, strings, trailing-comments, filename or header".to_owned(),
        )),
    }
}

/// `text-pattern` is two checks: the one with a `target` reads text, the legacy one without a
/// `target` checks the name inside a declaration like `identifier-pattern`.
fn text_pattern(body: &RuleBody, table: &ModifierTable) -> Result<BuiltCheck, BodyError> {
    if body.keys().any(|key| key == "target") {
        text_target(body, table)
    } else {
        legacy_name_pattern(body, table)
    }
}

/// The legacy form: `modifiers` lists the kinds that hold modifiers (the language table has them),
/// `required` and `excluded` name one modifier each.
fn legacy_name_pattern(body: &RuleBody, table: &ModifierTable) -> Result<BuiltCheck, BodyError> {
    let narrowing = Narrowing {
        modifiers: body.string("required")?.into_iter().collect(),
        not_modifiers: body.string("excluded")?.into_iter().collect(),
        inside: BTreeSet::new(),
        not_inside: body.optional_strings("not-inside")?,
    };
    let filter = NodeFilter::new(
        body.optional_strings("kinds")?,
        table.clone(),
        narrowing,
        Sources::All,
    );
    let name = NameSite {
        kind: body.required("name")?,
        skip: body.optional_strings("skip")?,
        position: Position::default(),
        escape: None,
    };
    Ok(unit(IdentifierPatternCheck::new(
        filter,
        name,
        pattern(body, "pattern")?,
        body.required("message")?,
        None,
    )))
}

fn text_target(body: &RuleBody, table: &ModifierTable) -> Result<BuiltCheck, BodyError> {
    let required = body.boolean_or("required", false)?;
    let at_match = match body.string_or("position", "line")?.as_str() {
        "line" => false,
        "match" => true,
        _ => {
            return Err(BodyError::Invalid(
                "position must be line or match".to_owned(),
            ));
        }
    };
    let target = target(&body.required("target")?)?;
    if at_match && !matches!(target, Target::Lines | Target::Code) {
        return Err(BodyError::Invalid(
            "the match position needs the lines or code target".to_owned(),
        ));
    }
    let rule = TextRule {
        target,
        pattern: pattern(body, "pattern")?,
        required,
        limit: body.integer_or("limit", usize::from(required))?,
        header_lines: body.integer_or("header-lines", 1)?,
        at_match,
        skip_inside: body.optional_strings("skip-inside")?,
        header_before: body.optional_strings("header-before")?,
        header_pattern: regex(body, "header-pattern")?,
        documented_files: body.optional_strings("documented-files")?,
        allow_byte_order_mark: body.boolean_or("allow-byte-order-mark", false)?,
    };
    Ok(unit(TextMatchCheck::new(
        filter(body, table.clone())?,
        rule,
        body.required("message")?,
    )))
}
