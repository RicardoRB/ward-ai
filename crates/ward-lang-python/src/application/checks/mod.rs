//! The declarative checks that only Python rules use, and the providers a Python run registers.
mod configured;
mod fragile;
mod flowed;
mod scoped;
mod simple;
pub mod taint;
mod weak_digest;

use crate::domain::checks::support::{
    Find, FindBoxed, FindCheck, FlowCheck, FlowFind, ScopedBoxed, ScopedCheck, UnitScopedBoxed,
};
use std::collections::BTreeMap;
use ward_analysis_api::domain::ir::Certainty;
use ward_analysis_engine::application::rule::{
    BodyError, BuiltCheck, CheckFactory, CheckGroup, CheckProvider, CoreCheckProvider, RuleBody,
};

/// The checks of the Python module. Each family is a group: its module names its checks, and
/// [`PythonCheckProvider`] only joins the groups.
#[derive(Debug, Clone, Copy, Default)]
pub struct PythonCheckProvider;

/// A check whose rule body is the `message` and, for a check that cannot prove its verdict, a
/// `certainty`.
pub(crate) fn message_only(find: Find) -> CheckFactory {
    CheckFactory::new(move |body: &RuleBody| {
        let certainty = body.string_or("certainty", "high")?;
        let certainty = Certainty::by_key(&certainty).ok_or_else(|| {
            BodyError::Invalid(format!("certainty must be high or low, not {certainty}"))
        })?;
        let check = FindCheck::new(body.required("message")?, Box::new(find)).with_certainty(certainty);
        Ok(BuiltCheck::Unit(Box::new(check)))
    })
}

/// A check whose finder reads the control-flow graphs of the unit.
pub(crate) fn flow(find: FlowFind) -> CheckFactory {
    CheckFactory::new(move |body: &RuleBody| {
        Ok(BuiltCheck::Unit(Box::new(FlowCheck::new(
            body.required("message")?,
            find,
        ))))
    })
}

/// A check whose finder reads the scopes of the unit; the rule body is the `message`.
pub(crate) fn scoped(build: fn() -> ScopedBoxed) -> CheckFactory {
    CheckFactory::new(move |body: &RuleBody| {
        let check = ScopedCheck::of_scopes(body.required("message")?, build());
        Ok(BuiltCheck::Unit(Box::new(check)))
    })
}

/// A scoped check whose finder reads more of the rule body than the `message`.
pub(crate) fn scoped_with_body(
    build: fn(&RuleBody) -> Result<ScopedBoxed, BodyError>,
) -> CheckFactory {
    CheckFactory::new(move |body: &RuleBody| {
        let check = ScopedCheck::of_scopes(body.required("message")?, build(body)?);
        Ok(BuiltCheck::Unit(Box::new(check)))
    })
}

/// A scoped check with a limit in the rule body, which `{max}` in the message stands for.
pub(crate) fn scoped_limit(key: &'static str, build: fn(usize) -> ScopedBoxed) -> CheckFactory {
    CheckFactory::new(move |body: &RuleBody| {
        let max = body.integer(key)?;
        let message = body.required("message")?.replace("{max}", &max.to_string());
        Ok(BuiltCheck::Unit(Box::new(ScopedCheck::of_scopes(
            message,
            build(max),
        ))))
    })
}

/// A scoped check whose finder also reads the unit.
pub(crate) fn scoped_unit(build: fn() -> UnitScopedBoxed) -> CheckFactory {
    CheckFactory::new(move |body: &RuleBody| {
        let certainty = body.string_or("certainty", "high")?;
        let certainty = Certainty::by_key(&certainty).ok_or_else(|| {
            BodyError::Invalid(format!("certainty must be high or low, not {certainty}"))
        })?;
        let check = ScopedCheck::new(body.required("message")?, build()).with_certainty(certainty);
        Ok(BuiltCheck::Unit(Box::new(check)))
    })
}

/// A check whose finder reads more of the rule body than the `message`.
pub(crate) fn with_body(build: fn(&RuleBody) -> Result<FindBoxed, BodyError>) -> CheckFactory {
    CheckFactory::new(move |body: &RuleBody| {
        let certainty = body.string_or("certainty", "high")?;
        let certainty = Certainty::by_key(&certainty).ok_or_else(|| {
            BodyError::Invalid(format!("certainty must be high or low, not {certainty}"))
        })?;
        let check = FindCheck::new(body.required("message")?, build(body)?).with_certainty(certainty);
        Ok(BuiltCheck::Unit(Box::new(check)))
    })
}

/// A check with a limit in the rule body, which `{max}` in the message stands for.
pub(crate) fn with_limit(key: &'static str, build: fn(usize) -> FindBoxed) -> CheckFactory {
    CheckFactory::new(move |body: &RuleBody| {
        let max = body.integer(key)?;
        let message = body.required("message")?.replace("{max}", &max.to_string());
        Ok(BuiltCheck::Unit(Box::new(FindCheck::new(
            message,
            build(max),
        ))))
    })
}

impl CheckProvider for PythonCheckProvider {
    fn name(&self) -> &str {
        "python"
    }

    fn checks(&self) -> BTreeMap<String, CheckFactory> {
        CheckGroup::joined(self.groups())
    }

    fn groups(&self) -> Vec<CheckGroup> {
        vec![
            CheckGroup::new("simple", simple::checks()),
            CheckGroup::new("configured", configured::checks()),
            CheckGroup::new("fragile", fragile::checks()),
            CheckGroup::new("scoped", scoped::checks()),
            CheckGroup::new("flowed", flowed::checks()),
            CheckGroup::new("weak_digest", weak_digest::checks()),
        ]
    }
}

/// Every provider a run over Python files registers: the shared checks, then the Python ones.
#[must_use]
pub fn python_providers() -> Vec<Box<dyn CheckProvider>> {
    vec![
        Box::new(CoreCheckProvider),
        Box::new(PythonCheckProvider),
        Box::new(taint::python_taint_provider()),
    ]
}
