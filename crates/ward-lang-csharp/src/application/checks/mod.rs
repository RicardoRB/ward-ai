//! The checks a run over C# files registers: the shared checks, the `csharp-scan` check for the
//! rules that compare a declaration with its documentation or with the declarations before it,
//! and the taint check over the bundled C# specifications. `forbidden-node` is the declarative
//! matcher's own.

mod sizes;
pub mod taint;

use crate::domain::exempt::{Exempted, Exemption};
use crate::domain::scan::scan;
use crate::domain::newer::{ConditionalCode, Form, NewerForm};
use crate::domain::{FlagParameterCheck, FrameProtectionCheck};
use crate::domain::typed::typed;
use std::collections::BTreeMap;
use std::sync::Arc;
use ward_analysis_api::domain::ir::Certainty;
use ward_analysis_engine::application::rule::{
    BodyError, BuiltCheck, CheckFactory, CheckProvider, CoreCheckProvider, RuleBody, forbidden_node,
};
use ward_analysis_engine::domain::check::ModifierTable;

/// The checks of the C# module.
#[derive(Clone)]
pub struct CSharpCheckProvider {
    /// What the rules that propose a newer form read of `#if` directives.
    code: Arc<dyn ConditionalCode>,
}

/// `csharp-newer-form`: a `forbidden-node` body that names the `form` it proposes, limited to the
/// code of projects that can use it.
fn csharp_newer_form(body: &RuleBody, table: &ModifierTable, code: &Arc<dyn ConditionalCode>) -> Result<BuiltCheck, BodyError> {
    let mut shapes = body.clone();
    let name = shapes.take_string("form").ok_or_else(|| BodyError::Invalid("'form' is required".to_owned()))?;
    let form = Form::named(&name).ok_or_else(|| BodyError::Invalid(format!("'form': no newer form is named '{name}'")))?;
    let shapes = forbidden_node(&shapes, table.clone())?;
    Ok(BuiltCheck::Unit(Box::new(NewerForm::new(Box::new(shapes), form, Arc::clone(code)))))
}

/// `csharp-unless`: the body of the check `of`, without the places the exemption `unless` covers.
fn csharp_unless(body: &RuleBody, table: &ModifierTable) -> Result<BuiltCheck, BodyError> {
    let mut shapes = body.clone();
    let of = shapes.take_string("of").ok_or_else(|| BodyError::Invalid("'of' is required".to_owned()))?;
    let name = shapes.take_string("unless").ok_or_else(|| BodyError::Invalid("'unless' is required".to_owned()))?;
    let exemption = Exemption::named(&name).ok_or_else(|| BodyError::Invalid(format!("'unless': no exemption is named '{name}'")))?;
    let inner = match CoreCheckProvider.checks().get(&of) {
        Some(factory) => factory.create_with(&shapes, table)?,
        None if of == "forbidden-node" => BuiltCheck::Unit(Box::new(forbidden_node(&shapes, table.clone())?)),
        None => return Err(BodyError::Invalid(format!("'of': no check is named '{of}'"))),
    };
    let BuiltCheck::Unit(inner) = inner else { return Err(BodyError::Invalid(format!("'of': '{of}' does not check one file at a time"))) };
    Ok(BuiltCheck::Unit(Box::new(Exempted::new(inner, exemption))))
}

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
        let code = Arc::clone(&self.code);
        BTreeMap::from([
            ("csharp-newer-form".to_owned(), CheckFactory::with_modifiers(move |body, table| csharp_newer_form(body, table, &code))),
            ("csharp-flag-parameter".to_owned(), CheckFactory::new(csharp_flag_parameter)),
            ("csharp-frame-protection".to_owned(), CheckFactory::new(csharp_frame_protection)),
            ("csharp-nesting-depth".to_owned(), CheckFactory::new(sizes::nesting_depth)),
            ("csharp-parameter-count".to_owned(), CheckFactory::new(sizes::parameter_count)),
            ("csharp-scan".to_owned(), CheckFactory::new(csharp_scan)),
            ("csharp-typed".to_owned(), CheckFactory::new(csharp_typed)),
            ("csharp-unless".to_owned(), CheckFactory::with_modifiers(csharp_unless)),
        ])
    }
}

/// Every provider a run over C# files registers: the shared checks, the C# ones, then the C#
/// taint check. `code` reads the conditional compilation of a file.
#[must_use]
pub fn csharp_providers(code: Arc<dyn ConditionalCode>) -> Vec<Box<dyn CheckProvider>> {
    vec![
        Box::new(CoreCheckProvider),
        Box::new(CSharpCheckProvider { code }),
        Box::new(taint::csharp_taint_provider()),
    ]
}
