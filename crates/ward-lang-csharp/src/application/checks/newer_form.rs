//! The check of the rules that propose a newer form of the language.
use crate::domain::newer::{ConditionalCode, Form, NewerForm};
use std::sync::Arc;
use ward_analysis_engine::application::rule::{BodyError, BuiltCheck, CheckFactory, RuleBody, forbidden_node};
use ward_analysis_engine::domain::check::ModifierTable;

/// `csharp-newer-form`: a `forbidden-node` body that names the `form` it proposes, limited to the
/// code of projects that can use it.
fn csharp_newer_form(body: &RuleBody, table: &ModifierTable, code: &Arc<dyn ConditionalCode>) -> Result<BuiltCheck, BodyError> {
    let mut shapes = body.clone();
    let name = shapes.take_string("form").ok_or_else(|| BodyError::Invalid("'form' is required".to_owned()))?;
    let form = Form::named(&name).ok_or_else(|| BodyError::Invalid(format!("'form': no newer form is named '{name}'")))?;
    let shapes = forbidden_node(&shapes, table.clone())?;
    Ok(BuiltCheck::Unit(Box::new(NewerForm::new(Box::new(shapes), form, Arc::clone(code)))))
}

/// `code` is what the rules read of `#if` directives.
pub(super) fn checks(code: Arc<dyn ConditionalCode>) -> Vec<(String, CheckFactory)> {
    let build = CheckFactory::with_modifiers(move |body, table| csharp_newer_form(body, table, &code));
    vec![("csharp-newer-form".to_owned(), build)]
}
