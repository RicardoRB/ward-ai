//! The factories of the checks that a finder function makes.
use crate::domain::checks::support::{Find, FindCheck, UnitFind, UnitFindCheck, UnitValueCheck, UnitValueFind, ValueCheck, ValueFind};
use ward_analysis_engine::application::rule::{BuiltCheck, CheckFactory};

pub(super) fn value_finder(mark: &'static str, find: ValueFind) -> CheckFactory {
    CheckFactory::new(move |body| Ok(BuiltCheck::Unit(Box::new(ValueCheck::new(body.required("message")?, mark, find)))))
}

pub(super) fn unit_value_finder(mark: &'static str, find: UnitValueFind) -> CheckFactory {
    CheckFactory::new(move |body| Ok(BuiltCheck::Unit(Box::new(UnitValueCheck::new(body.required("message")?, mark, find)))))
}

pub(super) fn unit_finder(find: UnitFind) -> CheckFactory {
    CheckFactory::new(move |body| Ok(BuiltCheck::Unit(Box::new(UnitFindCheck::new(body.required("message")?, find)))))
}

pub(super) fn finder(find: Find) -> CheckFactory {
    CheckFactory::new(move |body| {
        Ok(BuiltCheck::Unit(Box::new(FindCheck::new(
            body.required("message")?,
            find,
        ))))
    })
}
