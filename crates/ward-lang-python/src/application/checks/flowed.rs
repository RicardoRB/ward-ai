//! The checks that read the control-flow graphs of a unit.
use super::flow;
use crate::domain::checks as c;
use std::collections::BTreeMap;
use ward_analysis_engine::application::rule::CheckFactory;

pub(super) fn checks() -> BTreeMap<String, CheckFactory> {
    BTreeMap::from([
        (
            "used-before-assignment".to_owned(),
            flow(c::used_before_assignment),
        ),
        (
            "possibly-used-before-assignment".to_owned(),
            flow(c::possibly_used_before_assignment),
        ),
        (
            "undefined-loop-variable".to_owned(),
            flow(c::undefined_loop_variable),
        ),
    ])
}
