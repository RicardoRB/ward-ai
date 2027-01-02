//! The check of the rules that scan one tree (`domain::scan`).
use crate::domain::scan::scan;
use ward_analysis_api::domain::ir::Certainty;
use ward_analysis_engine::application::rule::{BodyError, BuiltCheck, CheckFactory, RuleBody};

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

pub(super) fn checks() -> Vec<(String, CheckFactory)> {
    vec![("csharp-scan".to_owned(), CheckFactory::new(csharp_scan))]
}
