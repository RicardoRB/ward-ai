//! The check of the rules that read the type facts (`domain::typed`).
use crate::domain::typed::typed;
use ward_analysis_engine::application::rule::{BodyError, BuiltCheck, CheckFactory, RuleBody};

/// `csharp-typed`: the rule named by the `rule` key of the body, with the `message`.
fn csharp_typed(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    let name = body.required("rule")?;
    let check = typed(&name, body.required("message")?)
        .ok_or_else(|| BodyError::Invalid(format!("'rule': no typed C# check is named '{name}'")))?;
    Ok(BuiltCheck::Unit(check))
}

pub(super) fn checks() -> Vec<(String, CheckFactory)> {
    vec![("csharp-typed".to_owned(), CheckFactory::new(csharp_typed))]
}
