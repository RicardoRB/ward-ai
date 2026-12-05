//! One `taint` check for the Python and Rust rules: each language module bundles its own
//! specifications, and a rule body names the files of one language (`taint/<language>/...`).

use std::collections::BTreeMap;
use ward_analysis_engine::application::rule::{BodyError, CheckFactory, CheckProvider, RuleBody};
use ward_analysis_engine::domain::rule::RuleConfigurationError;

const TAINT: &str = "taint";
const RUST_SPECS: &str = "taint/rust/";

/// The `taint` check that builds a Rust rule through the Rust specifications and any other rule
/// through `others`.
pub struct LanguageTaint {
    others: Option<CheckFactory>,
    rust: Option<CheckFactory>,
}

impl LanguageTaint {
    /// The check over the `taint` factories of `others` and `rust`.
    pub fn new(others: &dyn CheckProvider, rust: &dyn CheckProvider) -> Self {
        Self {
            others: others.checks().remove(TAINT),
            rust: rust.checks().remove(TAINT),
        }
    }
}

impl CheckProvider for LanguageTaint {
    fn name(&self) -> &str {
        TAINT
    }

    fn checks(&self) -> BTreeMap<String, CheckFactory> {
        let (others, rust) = (self.others.clone(), self.rust.clone());
        BTreeMap::from([(
            TAINT.to_owned(),
            CheckFactory::new(move |body: &RuleBody| {
                let names_rust = body.string_list("specs")?.iter().any(|spec| spec.starts_with(RUST_SPECS));
                let chosen = if names_rust { &rust } else { &others };
                chosen.as_ref().map_or_else(
                    || Err(BodyError::Configuration(RuleConfigurationError::new("no taint check for these specifications"))),
                    |factory| factory.create(body),
                )
            }),
        )])
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ward_lang_python::application::checks::python_providers;
    use ward_lang_rust::application::checks::taint::rust_taint_provider;

    fn built(specs: &str) -> bool {
        let python = python_providers().into_iter().find(|p| p.name() == TAINT).expect("python taint");
        let taint = LanguageTaint::new(python.as_ref(), &rust_taint_provider());
        let body = RuleBody::parse(&format!("check = \"taint\"\nmessage = \"m\"\nspecs = [{specs}]")).expect("body");
        taint.checks()[TAINT].create(&body).is_ok()
    }

    #[test]
    fn each_language_builds_its_own_specifications() {
        assert!(built("\"taint/rust/sources.toml\", \"taint/rust/ward-sql-injection.toml\""));
        assert!(built("\"taint/python/sources.toml\", \"taint/python/ward-sql-injection.toml\""));
        assert!(!built("\"taint/rust/missing.toml\""));
    }
}
