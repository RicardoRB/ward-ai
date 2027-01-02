//! The checks that read more files than one.
use crate::domain::{FlagParameterCheck, FrameProtectionCheck};
use ward_analysis_engine::application::rule::{BodyError, BuiltCheck, CheckFactory, RuleBody};

/// `csharp-flag-parameter`: the flag parameter rule, which reads the callers of every file.
fn csharp_flag_parameter(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    Ok(BuiltCheck::Project(Box::new(FlagParameterCheck::new(body.required("message")?))))
}

/// `csharp-frame-protection`: the missing frame protection rule, which reads the whole project of
/// each startup file.
fn csharp_frame_protection(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    Ok(BuiltCheck::Project(Box::new(FrameProtectionCheck::new(body.required("message")?))))
}

pub(super) fn checks() -> Vec<(String, CheckFactory)> {
    vec![
        ("csharp-flag-parameter".to_owned(), CheckFactory::new(csharp_flag_parameter)),
        ("csharp-frame-protection".to_owned(), CheckFactory::new(csharp_frame_protection)),
    ]
}
