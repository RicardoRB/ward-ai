//! The shapes of a call that meet the criteria of a rule and are still proven harmless. A rule
//! names its shape with the `exempt` key.
use crate::domain::checks::collections::buffer_bounds::{TYPE_DECLARATIONS, accounted_array};
use crate::domain::checks::classes::closed_type::cannot_be_subclassed;
use crate::domain::checks::strings::compared_charset::harmless_default_charset;
use crate::domain::checks::strings::computed_charset::{computed_charset_name, constant_argument};
use crate::domain::checks::control_flow::conditional_trace::conditional_trace;
use crate::domain::checks::dates::date_boundary::date_boundary;
use crate::domain::checks::calls::discards::run_for_its_work;
use crate::domain::checks::strings::locale_overload::locale_overload_delegate;
use crate::domain::checks::serialization::trusted_stream::trusted_stream;
use crate::domain::checks::calls::unused_on_purpose::unused_on_purpose;
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_api::domain::types::{FactKind, UnitTypeFacts};
use ward_analysis_engine::domain::check::Visit;
use ward_analysis_engine::domain::rule::FactNeed;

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
    /// `super.run()` in a `run` method, which is the running thread's own work.
    SuperRun,
    /// A call on what a `ThreadLocal` hands out, which only one thread holds.
    ThreadConfined,
    /// A result that programs a mock, belongs to a call expected to throw, or has no value.
    UnusedOnPurpose,
    /// A call whose only argument is a constant.
    ConstantArgument,
    /// A call in a `finally` block.
    InFinally,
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
            "super-run" => Some(Self::SuperRun),
            "thread-confined" => Some(Self::ThreadConfined),
            "unused-on-purpose" => Some(Self::UnusedOnPurpose),
            "constant-argument" => Some(Self::ConstantArgument),
            "in-finally" => Some(Self::InFinally),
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
            Self::ComputedCharsetName
            | Self::HarmlessDefaultCharset
            | Self::ConstantArgument => {
                need.facts.insert(FactKind::Constant);
            }
            Self::Nothing
            | Self::DeliberateDiscard
            | Self::ConditionalTrace
            | Self::DateBoundary
            | Self::ClosedType
            | Self::SuperRun
            | Self::ThreadConfined
            | Self::UnusedOnPurpose
            | Self::InFinally => {}
        }
        need
    }

    /// Whether the call at `visit` has this shape.
    #[must_use]
    pub fn covers(self, visit: &Visit, types: &UnitTypeFacts) -> bool {
        match self {
            Self::Nothing => false,
            Self::InFinally => visit.ancestors.iter().any(|node| node.kind == "finallyBlock"),
            Self::AccountedArray => accounted_array(visit, types),
            Self::DeliberateDiscard => types.call_target(&visit.node.span).is_some_and(run_for_its_work),
            Self::ConditionalTrace => conditional_trace(visit),
            Self::HarmlessDefaultCharset => harmless_default_charset(visit, types),
            Self::DateBoundary => date_boundary(visit, types),
            Self::LocaleOverload => locale_overload_delegate(visit, types),
            Self::ComputedCharsetName => computed_charset_name(visit, types),
            Self::TrustedStream => trusted_stream(visit, types),
            Self::ClosedType => constructed_type_is_closed(visit),
            Self::SuperRun => super_run(visit),
            Self::ThreadConfined => thread_confined(visit, types),
            Self::UnusedOnPurpose => unused_on_purpose(visit, types),
            Self::ConstantArgument => constant_argument(visit, types),
        }
    }
}

/// Whether the type under construction around the call, or else the type that holds it, can have
/// no subclass. An anonymous class inside a constructor does not finish that constructor.
fn constructed_type_is_closed(visit: &Visit) -> bool {
    let constructor = visit.ancestors.iter().rposition(|node| node.kind == "constructorDeclaration");
    cannot_be_subclassed(&visit.ancestors[..constructor.unwrap_or(visit.ancestors.len())])
}

/// Whether the call is `super.run()` written in a method named `run` that takes nothing.
fn super_run(visit: &Visit) -> bool {
    let on_super = visit
        .node
        .children
        .first()
        .is_some_and(|receiver| ward_analysis_engine::domain::check::text(receiver) == "super");
    on_super
        && visit
            .ancestors
            .iter()
            .rev()
            .find(|node| node.kind == "methodDeclaration")
            .is_some_and(|method| {
                method.children.iter().any(|c| c.kind == "identifier" && ward_analysis_engine::domain::check::text(c) == "run")
                    && method.children.iter().any(|c| c.kind == "formalParameters" && c.children.len() == 2)
            })
}

/// Whether the receiver of the call is what a `ThreadLocal` of this file returns, one that makes
/// a new object for each thread and is never set to another.
fn thread_confined(visit: &Visit, types: &UnitTypeFacts) -> bool {
    let Some(receiver) = visit.node.children.first() else {
        return false;
    };
    let from_thread_local = types
        .call_target(&receiver.span)
        .and_then(|source| source.declaring_type.as_ref())
        .is_some_and(|owner| owner.name == "java.lang.ThreadLocal");
    let holder = receiver.children.first().map(written).unwrap_or_default();
    let name = holder.rsplit('.').next().unwrap_or_default();
    from_thread_local
        && visit
            .ancestors
            .first()
            .is_some_and(|root| crate::domain::checks::concurrency::per_thread::per_thread(root, name))
}

fn written(node: &SyntaxNode) -> String {
    ward_analysis_engine::domain::check::text(node)
}
