//! The factories of the module directive and module import checks.
use super::typed::built;
use crate::domain::checks::imports::module_order::{
    ModulePlacement, module_directive_order, module_import_order,
};
use std::collections::BTreeMap;
use ward_analysis_engine::application::rule::{BodyError, BuiltCheck, CheckFactory, RuleBody};

pub(super) fn checks() -> BTreeMap<String, CheckFactory> {
    BTreeMap::from([
        (
            "module-directive-order".to_owned(),
            CheckFactory::new(directive_order),
        ),
        (
            "module-import-order".to_owned(),
            CheckFactory::new(import_order),
        ),
    ])
}

fn directive_order(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    let order = if body.contains("order") {
        body.string_list("order")?
    } else {
        Vec::new()
    };
    let separation = body.boolean_or("validate-block-separation", true)?;
    built(body, module_directive_order(order, separation))
}

fn import_order(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    let placement = match body.string_or("option", "top")?.as_str() {
        "top" => ModulePlacement::Top,
        "bottom" => ModulePlacement::Bottom,
        other => return Err(BodyError::Invalid(format!("option: {other}"))),
    };
    let separated = body.boolean_or("separated", false)?;
    built(body, module_import_order(placement, separated))
}
