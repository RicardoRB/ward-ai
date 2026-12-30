//! The factories of the JSX and ARIA checks: the checks that read Biome 2.5.15's mirrored ARIA
//! tables, and the JSX checks that read only the element, its attributes and its text.
mod tables;

use crate::domain::checks::aria::{
    ActivedescendantTabindexCheck, AmbiguousAnchorTextCheck, AriaHiddenOnFocusableCheck,
    AriaPropsCheck, AriaPropsForRoleCheck, AriaPropsSupportedByRoleCheck, AriaRoleCheck,
    AriaUnsupportedElementsCheck, AriaValuesCheck, AutofocusCheck, BlankTargetCheck,
    DuplicatePropsCheck, ElementSpec, ForwardRefCheck, GoogleFontDisplayCheck, HandlerPair, HeaderScopeCheck,
    InteractiveToNoninteractiveRoleCheck, JsxAttributeValueCheck, JsxEmptyElementCheck,
    JsxHandlerPairCheck, JsxRequiredAttributeCheck, LabelWithoutControlCheck, MediaCaptionCheck,
    MisplacedListElementCheck, NoRedundantRolesCheck, NoninteractiveElementInteractionsCheck,
    NoninteractiveTabindexCheck, NoninteractiveToInteractiveRoleCheck, RedundantAltCheck,
    SemanticElementCheck, StaticElementInteractionsCheck, SuspiciousSemicolonCheck, SvgTitleCheck,
    TableCheck, UnsafeIframeSandboxCheck, UseFocusableInteractiveCheck, UselessFragmentsCheck,
    ValidAutocompleteCheck, ValidLangCheck, ValueRule, VoidElementChildrenCheck,
};
use std::collections::BTreeMap;
use ward_analysis_engine::application::rule::{BodyError, BuiltCheck, CheckFactory, RuleBody};
use ward_analysis_engine::domain::check::RuleCheck;
use ward_analysis_engine::domain::regex::JavaRegex;

const MESSAGE: &str = "message";

/// The checks of this family by name.
pub(super) fn checks() -> BTreeMap<String, CheckFactory> {
    let mut checks = table_checks();
    checks.extend(interaction_checks());
    checks.extend(markup_checks());
    checks.extend(attribute_checks());
    checks
}

fn unit(check: impl RuleCheck + 'static) -> BuiltCheck {
    BuiltCheck::Unit(Box::new(check))
}

fn entry(name: &str, factory: CheckFactory) -> (String, CheckFactory) {
    (name.to_owned(), factory)
}

/// A check that reads the ARIA tables and carries a message.
fn table<C: RuleCheck + 'static>(make: fn(TableCheck) -> C) -> CheckFactory {
    CheckFactory::new(move |body| {
        let table = tables::load()?;
        Ok(unit(make(TableCheck::new(table, body.required(MESSAGE)?))))
    })
}

/// A check that carries only a message.
fn message<C: RuleCheck + 'static>(make: fn(String) -> C) -> CheckFactory {
    CheckFactory::new(move |body| Ok(unit(make(body.required(MESSAGE)?))))
}

fn pattern(text: &str) -> Result<JavaRegex, BodyError> {
    JavaRegex::new(text).map_err(|error| BodyError::Invalid(error.to_string()))
}

fn table_checks() -> BTreeMap<String, CheckFactory> {
    BTreeMap::from([
        entry("node-aria-props-for-role", table(AriaPropsForRoleCheck)),
        entry(
            "node-aria-props-supported-by-role",
            table(AriaPropsSupportedByRoleCheck),
        ),
        entry(
            "node-aria-unsupported-elements",
            table(AriaUnsupportedElementsCheck),
        ),
        entry(
            "node-activedescendant-tabindex",
            table(ActivedescendantTabindexCheck),
        ),
        entry("node-aria-props", table(AriaPropsCheck)),
        entry("node-aria-role", table(AriaRoleCheck)),
        entry("node-aria-values", table(AriaValuesCheck)),
        entry("node-semantic-element", table(SemanticElementCheck)),
        entry("node-svg-title", table(SvgTitleCheck)),
    ])
}

fn interaction_checks() -> BTreeMap<String, CheckFactory> {
    BTreeMap::from([
        entry(
            "node-noninteractive-tabindex",
            table(NoninteractiveTabindexCheck),
        ),
        entry(
            "node-noninteractive-to-interactive-role",
            table(NoninteractiveToInteractiveRoleCheck),
        ),
        entry(
            "node-interactive-to-noninteractive-role",
            table(InteractiveToNoninteractiveRoleCheck),
        ),
        entry(
            "node-noninteractive-element-interactions",
            table(NoninteractiveElementInteractionsCheck),
        ),
        entry(
            "node-static-element-interactions",
            table(StaticElementInteractionsCheck),
        ),
        entry(
            "node-aria-hidden-on-focusable",
            table(AriaHiddenOnFocusableCheck),
        ),
        entry(
            "node-use-focusable-interactive",
            table(UseFocusableInteractiveCheck),
        ),
        entry("node-no-redundant-roles", table(NoRedundantRolesCheck)),
    ])
}

fn markup_checks() -> BTreeMap<String, CheckFactory> {
    BTreeMap::from([
        entry(
            "node-unsafe-iframe-sandbox",
            message(UnsafeIframeSandboxCheck),
        ),
        entry("node-header-scope", message(HeaderScopeCheck)),
        entry("node-redundant-alt", message(RedundantAltCheck)),
        entry(
            "node-ambiguous-anchor-text",
            CheckFactory::new(ambiguous_anchor_text),
        ),
        entry("node-valid-lang", message(ValidLangCheck)),
        entry(
            "node-label-without-control",
            message(LabelWithoutControlCheck),
        ),
        entry(
            "node-misplaced-list-element",
            message(MisplacedListElementCheck),
        ),
        entry(
            "node-suspicious-semicolon",
            message(SuspiciousSemicolonCheck),
        ),
        entry("node-google-font-display", message(GoogleFontDisplayCheck)),
        entry("node-valid-autocomplete", message(ValidAutocompleteCheck)),
    ])
}

fn attribute_checks() -> BTreeMap<String, CheckFactory> {
    BTreeMap::from([
        entry("node-autofocus", message(AutofocusCheck)),
        entry("node-jsx-blank-target", CheckFactory::new(blank_target)),
        entry(
            "node-jsx-required-attribute",
            CheckFactory::new(required_attribute),
        ),
        entry("node-jsx-handler-pair", CheckFactory::new(handler_pair)),
        entry("node-jsx-empty-element", CheckFactory::new(empty_element)),
        entry("node-media-caption", message(MediaCaptionCheck)),
        entry("node-useless-fragments", message(UselessFragmentsCheck)),
        entry("node-react-forward-ref", message(ForwardRefCheck)),
        entry(
            "node-void-element-children",
            CheckFactory::new(void_element_children),
        ),
        entry("node-jsx-duplicate-props", message(DuplicatePropsCheck)),
        entry(
            "node-jsx-attribute-value",
            CheckFactory::new(attribute_value),
        ),
    ])
}

fn ambiguous_anchor_text(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    Ok(unit(AmbiguousAnchorTextCheck {
        words: body.strings("words")?,
        message: body.required(MESSAGE)?,
    }))
}

fn blank_target(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    Ok(unit(BlankTargetCheck {
        allow_domains: body.optional_strings("allow-domains")?,
        allow_no_referrer: body.boolean_or("allow-no-referrer", true)?,
        message: body.required(MESSAGE)?,
    }))
}

fn required_attribute(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    let invalid = body
        .string("invalid")?
        .map(|text| pattern(&text))
        .transpose()?;
    Ok(unit(JsxRequiredAttributeCheck {
        elements: ElementSpec::all(&body.optional_strings("elements")?),
        attribute: body.required("attribute")?,
        rule: ValueRule {
            values: body.optional_strings("values")?,
            invalid,
            silent_on_spread: body.boolean_or("silent-on-spread", false)?,
        },
        named_by_aria: ElementSpec::all(&body.optional_strings("named-by-aria")?),
        missing_on_spread: body.boolean_or("missing-silent-on-spread", false)?,
        message: body.required(MESSAGE)?,
    }))
}

fn handler_pair(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    let pairs = body
        .optional_strings("pairs")?
        .iter()
        .map(|text| {
            HandlerPair::parse(text)
                .ok_or_else(|| BodyError::Invalid(format!("a pair needs a colon: {text}")))
        })
        .collect::<Result<_, _>>()?;
    Ok(unit(JsxHandlerPairCheck {
        pairs,
        exempt: ElementSpec::all(&body.optional_strings("exempt")?),
        silent_on_spread: body.boolean_or("silent-on-spread", false)?,
        skip_hidden: body.boolean_or("skip-hidden", false)?,
        message: body.required(MESSAGE)?,
    }))
}

fn empty_element(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    Ok(unit(JsxEmptyElementCheck {
        elements: ElementSpec::all(&body.optional_strings("elements")?),
        exempt: body.optional_strings("exempt")?,
        message: body.required(MESSAGE)?,
        skip_props: body.boolean_or("skip-props", false)?,
    }))
}

fn void_element_children(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    Ok(unit(VoidElementChildrenCheck {
        elements: ElementSpec::all(&body.optional_strings("elements")?),
        message: body.required(MESSAGE)?,
    }))
}

fn attribute_value(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    Ok(unit(JsxAttributeValueCheck {
        attribute: body.string("attribute")?,
        at_expression: body.string("at")?.as_deref() == Some("expression"),
        text: pattern(&body.required("text")?)?,
        message: body.required(MESSAGE)?,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_check_of_the_family_is_registered() {
        let names = checks();
        assert_eq!(names.len(), 38);
        assert!(names.contains_key("node-aria-props"));
        assert!(names.contains_key("node-useless-fragments"));
        assert!(names.contains_key("node-react-forward-ref"));
    }

    #[test]
    fn a_table_check_builds_from_its_message() {
        let body = RuleBody::parse("message = \"m\"").expect("valid body");
        let factory = &checks()["node-aria-role"];
        assert!(factory.create(&body).is_ok());
        let empty = RuleBody::parse("").expect("valid body");
        assert!(factory.create(&empty).is_err());
    }
}
