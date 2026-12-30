//! The checks a run over C# files registers: the shared checks, the `csharp-scan` check for the
//! rules that compare a declaration with its documentation or with the declarations before it,
//! and the taint check over the bundled C# specifications. `forbidden-node` is the declarative
//! matcher's own.

mod sizes;
pub mod taint;

use crate::domain::scan::scan;
use crate::domain::{FlagParameterCheck, FrameProtectionCheck};
use crate::domain::typed::typed;
use std::collections::BTreeMap;
use ward_analysis_api::domain::ir::Certainty;
use ward_analysis_engine::application::rule::{
    BodyError, BuiltCheck, CheckFactory, CheckProvider, CoreCheckProvider, RuleBody,
};

/// The checks of the C# module.
#[derive(Debug, Clone, Copy, Default)]
pub struct CSharpCheckProvider;

/// `csharp-scan`: the rule named by the `rule` key of the body, with the `message`.
fn csharp_scan(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    let name = body.required("rule")?;
    let certainty = body.string_or("certainty", "high")?;
    let certainty = Certainty::by_key(&certainty)
        .ok_or_else(|| BodyError::Invalid(format!("certainty must be high or low, not {certainty}")))?;
    let check = scan(&name, body.required("message")?, certainty)
        .ok_or_else(|| BodyError::Invalid(format!("'rule': no C# scan is named '{name}'")))?;
    Ok(BuiltCheck::Unit(check))
}

/// `csharp-flag-parameter`: the flag parameter rule, which reads the callers of every file.
fn csharp_flag_parameter(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    Ok(BuiltCheck::Project(Box::new(FlagParameterCheck::new(body.required("message")?))))
}

/// `csharp-frame-protection`: the missing frame protection rule, which reads the whole project of
/// each startup file.
fn csharp_frame_protection(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    Ok(BuiltCheck::Project(Box::new(FrameProtectionCheck::new(body.required("message")?))))
}

/// `csharp-typed`: the rule named by the `rule` key of the body, with the `message`.
fn csharp_typed(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    let name = body.required("rule")?;
    let check = typed(&name, body.required("message")?)
        .ok_or_else(|| BodyError::Invalid(format!("'rule': no typed C# check is named '{name}'")))?;
    Ok(BuiltCheck::Unit(check))
}

impl CheckProvider for CSharpCheckProvider {
    fn name(&self) -> &str {
        "csharp"
    }

    fn checks(&self) -> BTreeMap<String, CheckFactory> {
        BTreeMap::from([
            ("csharp-flag-parameter".to_owned(), CheckFactory::new(csharp_flag_parameter)),
            ("csharp-frame-protection".to_owned(), CheckFactory::new(csharp_frame_protection)),
            ("csharp-nesting-depth".to_owned(), CheckFactory::new(sizes::nesting_depth)),
            ("csharp-parameter-count".to_owned(), CheckFactory::new(sizes::parameter_count)),
            ("csharp-scan".to_owned(), CheckFactory::new(csharp_scan)),
            ("csharp-typed".to_owned(), CheckFactory::new(csharp_typed)),
        ])
    }
}

/// Every provider a run over C# files registers: the shared checks, the C# ones, then the C#
/// taint check.
#[must_use]
pub fn csharp_providers() -> Vec<Box<dyn CheckProvider>> {
    vec![
        Box::new(CoreCheckProvider),
        Box::new(CSharpCheckProvider),
        Box::new(taint::csharp_taint_provider()),
    ]
}
