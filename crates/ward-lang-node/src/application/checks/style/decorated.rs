//! The factory of the decorated-class check, which reads one condition group per key family.

use super::regex;
use crate::domain::checks::style::{
    ClassCondition, DecoratedClassCheck, DecoratedFilters, MemberCondition, NameCondition,
    NodeCondition, ScopeCondition,
};
use std::collections::BTreeMap;
use ward_analysis_engine::application::rule::{BodyError, BuiltCheck, CheckFactory, RuleBody};
use ward_analysis_engine::domain::regex::JavaRegex;

/// The pattern under `key`, if the body has one.
fn pattern(body: &RuleBody, key: &str) -> Result<Option<JavaRegex>, BodyError> {
    body.string(key)?.map(|text| regex(key, &text)).transpose()
}

fn enclosing(body: &RuleBody) -> Result<ClassCondition, BodyError> {
    let entries = body
        .string_map("classes")?
        .into_iter()
        .map(|(decorator, text)| Ok((regex("classes", &decorator)?, regex("classes", &text)?)))
        .collect::<Result<Vec<_>, BodyError>>()?;
    Ok(ClassCondition {
        decorator: pattern(body, "class-decorator")?,
        entries,
        implements_not: body.string("implements-not")?,
    })
}

fn member(body: &RuleBody) -> Result<MemberCondition, BodyError> {
    Ok(MemberCondition {
        decorator: pattern(body, "member-decorator")?,
        has: body.optional_strings("member-has")?,
        not_text: pattern(body, "member-not-text")?,
    })
}

fn node(body: &RuleBody) -> Result<NodeCondition, BodyError> {
    let exempt_active = match body.string("exempt-when")? {
        None => true,
        Some(key) => body.boolean_or(&key, false)?,
    };
    Ok(NodeCondition {
        text: pattern(body, "text")?,
        exempt: if exempt_active {
            pattern(body, "exempt")?
        } else {
            None
        },
        in_class_decorator: body.boolean_or("in-class-decorator", false)?,
        not_inside_text: pattern(body, "not-inside-text")?,
        inherited_allowed: body.boolean_or("inherited-allowed", false)?,
    })
}

fn scope(body: &RuleBody) -> Result<ScopeCondition, BodyError> {
    Ok(ScopeCondition {
        inside: body.optional_strings("inside")?,
        parent: body.optional_strings("parent")?,
        not_child: body.optional_strings("not-child")?,
    })
}

fn name(body: &RuleBody) -> Result<NameCondition, BodyError> {
    Ok(NameCondition {
        heritage_missing: body.string_map("heritage-missing")?,
        alias: pattern(body, "alias")?,
        allowed: body.optional_strings("allowed-names")?,
        aria: body.boolean_or("aria", false)?,
    })
}

fn create(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    let filters = DecoratedFilters {
        enclosing: enclosing(body)?,
        member: member(body)?,
        node: node(body)?,
        scope: scope(body)?,
        name: name(body)?,
    };
    Ok(BuiltCheck::Unit(Box::new(DecoratedClassCheck::new(
        body.strings("kinds")?,
        filters,
        body.required("message")?,
    ))))
}

/// The checks of this family by name.
pub(super) fn checks() -> BTreeMap<String, CheckFactory> {
    BTreeMap::from([("node-decorated-class".to_owned(), CheckFactory::new(create))])
}
