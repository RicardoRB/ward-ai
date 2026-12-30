//! The shapes of a call that meet the criteria of a rule and are still proven harmless. A rule
//! names its shape with the `exempt` key.
use super::buffer_bounds::{TYPE_DECLARATIONS, accounted_array};
use super::closed_type::cannot_be_subclassed;
use super::compared_charset::harmless_default_charset;
use super::computed_charset::computed_charset_name;
use super::conditional_trace::conditional_trace;
use super::date_boundary::date_boundary;
use super::discards::run_for_its_work;
use super::locale_overload::locale_overload_delegate;
use super::support::descendants;
use super::trusted_stream::trusted_stream;
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_api::domain::types::{FactKind, UnitTypeFacts};
use ward_analysis_engine::domain::check::Visit;
use ward_analysis_engine::domain::rule::FactNeed;

const EXPRESSION: &str = "expression";
const EXPRESSION_LIST: &str = "expressionList";

/// A shape of call that a criteria set leaves out.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Exempt {
    /// No call is left out.
    Nothing,
    /// `array()` where the whole backing array is meant or the bounds are read beside it.
    AccountedArray,
    /// `hashCode()`, and a `parse` or `valueOf` of a text, whose dropped result is deliberate.
    DeliberateDiscard,
    /// A trace printed behind a condition in a catch block that handles the error anyway.
    ConditionalTrace,
    /// A call without a charset on an empty text, or compared with one that names
    /// `Charset.defaultCharset()`.
    HarmlessDefaultCharset,
    /// A `java.util.Date` at the border to code that asks for one.
    DateBoundary,
    /// The no-`Locale` half of a pair of overloads that does nothing but change the case.
    LocaleOverload,
    /// A charset name that is a value of the program, not a constant written in it.
    ComputedCharsetName,
    /// Deserialization from the stream of a `readObject` or `readExternal` hook or of bytes serialized here.
    TrustedStream,
    /// A call in a type that can have no subclass.
    ClosedType,
}

impl Exempt {
    /// The shape a rule names.
    #[must_use]
    pub fn named(name: &str) -> Option<Self> {
        match name {
            "" => Some(Self::Nothing),
            "accounted-array" => Some(Self::AccountedArray),
            "deliberate-discard" => Some(Self::DeliberateDiscard),
            "conditional-trace" => Some(Self::ConditionalTrace),
            "harmless-default-charset" => Some(Self::HarmlessDefaultCharset),
            "date-boundary" => Some(Self::DateBoundary),
            "locale-overload" => Some(Self::LocaleOverload),
            "computed-charset-name" => Some(Self::ComputedCharsetName),
            "trusted-stream" => Some(Self::TrustedStream),
            "closed-type" => Some(Self::ClosedType),
            _ => None,
        }
    }

    /// `need` with what deciding the shape reads added to it.
    #[must_use]
    pub fn extend(self, mut need: FactNeed) -> FactNeed {
        match self {
            Self::AccountedArray | Self::LocaleOverload | Self::TrustedStream => {
                need.node_kinds
                    .extend(TYPE_DECLARATIONS.map(str::to_owned));
                need.facts.insert(FactKind::Members);
            }
            Self::ComputedCharsetName | Self::HarmlessDefaultCharset => {
                need.facts.insert(FactKind::Constant);
            }
            Self::Nothing
            | Self::DeliberateDiscard
            | Self::ConditionalTrace
            | Self::DateBoundary
            | Self::ClosedType => {}
        }
        need
    }

    /// Whether the call at `visit` has this shape.
    #[must_use]
    pub fn covers(self, visit: &Visit, types: &UnitTypeFacts) -> bool {
        match self {
            Self::Nothing => false,
            Self::AccountedArray => accounted_array(visit, types),
            Self::DeliberateDiscard => types.call_target(&visit.node.span).is_some_and(run_for_its_work),
            Self::ConditionalTrace => conditional_trace(visit),
            Self::HarmlessDefaultCharset => harmless_default_charset(visit, types),
            Self::DateBoundary => date_boundary(visit, types),
            Self::LocaleOverload => locale_overload_delegate(visit, types),
            Self::ComputedCharsetName => computed_charset_name(visit, types),
            Self::TrustedStream => trusted_stream(visit, types),
            Self::ClosedType => cannot_be_subclassed(&visit.ancestors),
        }
    }
}

/// The argument expressions of a method call or of a `new` expression, in order.
pub(super) fn arguments_of(expression: &SyntaxNode) -> Vec<&SyntaxNode> {
    let holder = expression.children.iter().find_map(|part| match part.kind.as_str() {
        "methodCall" => Some(part),
        "creator" => part.children.iter().find(|c| c.kind == "classCreatorRest"),
        _ => None,
    });
    holder
        .and_then(|h| h.children.iter().find(|c| c.kind == "arguments"))
        .and_then(|arguments| descendants(arguments, EXPRESSION_LIST).into_iter().next())
        .map(|list| {
            list.children
                .iter()
                .filter(|node| node.kind == EXPRESSION)
                .collect()
        })
        .unwrap_or_default()
}

/// The method or constructor call of which the node at `visit` is an argument, as the call's
/// expression.
pub(super) fn call_taking<'a>(visit: &Visit<'a>) -> Option<&'a SyntaxNode> {
    let mut up = visit.ancestors.iter().rev();
    if up.next()?.kind != EXPRESSION_LIST || up.next()?.kind != "arguments" {
        return None;
    }
    let call = match up.next()?.kind.as_str() {
        "methodCall" => up.next()?,
        "classCreatorRest" => {
            up.next()?;
            up.next()?
        }
        _ => return None,
    };
    (call.kind == EXPRESSION).then_some(*call)
}

/// The name of the method a node calls on its receiver: `b` in `a.b()`.
pub(super) fn called_name(expression: &SyntaxNode) -> Option<String> {
    let call = expression.children.iter().find(|c| c.kind == "methodCall")?;
    let identifier = call.children.iter().find(|c| c.kind == "identifier")?;
    Some(ward_analysis_engine::domain::check::text(identifier))
}

/// The expression that calls a method on the node at `visit`: `node.m()` in `node.m()`.
pub(super) fn call_on<'a>(visit: &Visit<'a>) -> Option<&'a SyntaxNode> {
    let parent = *visit.ancestors.last()?;
    let receives = parent.kind == EXPRESSION
        && parent.children.first().is_some_and(|first| first.span == visit.node.span);
    (receives && called_name(parent).is_some()).then_some(parent)
}
