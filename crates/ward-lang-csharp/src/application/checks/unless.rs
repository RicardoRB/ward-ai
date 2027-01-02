//! The check that leaves out of another check the places an exemption covers.
use crate::domain::exempt::{Exempted, Exemption};
use ward_analysis_engine::application::rule::{BodyError, BuiltCheck, CheckFactory, CheckProvider, CoreCheckProvider, RuleBody, forbidden_node};
use ward_analysis_engine::domain::check::ModifierTable;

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

pub(super) fn checks() -> Vec<(String, CheckFactory)> {
    vec![("csharp-unless".to_owned(), CheckFactory::with_modifiers(csharp_unless))]
}
