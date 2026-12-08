//! Licenses: SPDX expressions, normalization of declared names, and the allow or deny policy.

mod catalog;
mod expression;
mod normalizer;
mod parser;
mod policy;

pub use catalog::{LicenseCatalog, LicenseTexts};
pub use expression::LicenseExpression;
pub use normalizer::LicenseNormalizer;
pub use parser::parse_expression;
pub use policy::{LicensePolicy, LicenseSettings, LicenseVerdict, Mode, Outcome};

use super::dependency::Dependency;
use super::project::Project;

/// What a package declares: one entry per `<license>` of its POM or its equivalent.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeclaredLicense {
    pub entries: Vec<DeclaredEntry>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeclaredEntry {
    pub name: String,
    pub url: String,
}

impl DeclaredEntry {
    pub fn new(name: &str, url: &str) -> DeclaredEntry {
        DeclaredEntry { name: name.trim().to_owned(), url: url.trim().to_owned() }
    }

    fn describe(&self) -> &str {
        if self.name.is_empty() { &self.url } else { &self.name }
    }
}

impl DeclaredLicense {
    pub fn of(name: &str) -> DeclaredLicense {
        DeclaredLicense { entries: vec![DeclaredEntry::new(name, "")] }
    }

    /// A declared license needs at least one entry.
    pub fn new(entries: Vec<DeclaredEntry>) -> DeclaredLicense {
        assert!(!entries.is_empty(), "A declared license needs at least one entry");
        DeclaredLicense { entries }
    }

    pub fn describe(&self) -> String {
        self.entries.iter().map(DeclaredEntry::describe).collect::<Vec<_>>().join(" | ")
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reason {
    NotInstalled,
    VersionMismatch,
    NoLicenseDeclared,
    Unrecognized,
}

impl Reason {
    /// The constant name of 0.12.x, which the debug log prints.
    pub fn name(self) -> &'static str {
        match self {
            Reason::NotInstalled => "NOT_INSTALLED",
            Reason::VersionMismatch => "VERSION_MISMATCH",
            Reason::NoLicenseDeclared => "NO_LICENSE_DECLARED",
            Reason::Unrecognized => "UNRECOGNIZED",
        }
    }
}

/// Either the declared license and where it was read, or why none was found.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LicenseLookup {
    pub license: Option<DeclaredLicense>,
    pub reason: Option<Reason>,
    pub detail: String,
}

impl LicenseLookup {
    pub fn found(license: DeclaredLicense, source: &str) -> LicenseLookup {
        LicenseLookup { license: Some(license), reason: None, detail: source.to_owned() }
    }

    pub fn missing(reason: Reason, detail: &str) -> LicenseLookup {
        LicenseLookup { license: None, reason: Some(reason), detail: detail.to_owned() }
    }

    pub fn present(&self) -> bool {
        self.license.is_some()
    }
}

/// Reads the declared license of one package from local metadata, never from the network.
pub trait LicenseMetadata {
    fn lookup(&self, project: &Project, module_path: &str, dependency: &Dependency) -> LicenseLookup;
}

#[cfg(test)]
pub(crate) use fake_catalog::FakeCatalog;

#[cfg(test)]
mod fake_catalog {
    use super::LicenseCatalog;

    /// A catalog of three licenses, an alias and a deprecated id.
    pub struct FakeCatalog;

    impl LicenseCatalog for FakeCatalog {
        fn id(&self, id: &str) -> Option<String> {
            ["Apache-2.0", "MIT", "GPL-3.0-only", "GPL-2.0-only", "Classpath-exception-2.0"]
                .iter()
                .find(|known| known.eq_ignore_ascii_case(id.trim()))
                .map(|known| (*known).to_owned())
                .or_else(|| id.eq_ignore_ascii_case("GPL-2.0").then(|| "GPL-2.0-only".to_owned()))
        }

        fn alias(&self, name_or_url: &str) -> Option<String> {
            match name_or_url.to_lowercase().as_str() {
                "the apache software license, version 2.0" | "https://www.apache.org/licenses/license-2.0" => Some("Apache-2.0".to_owned()),
                _ => None,
            }
        }

        fn classifier(&self, _: &str) -> Option<String> {
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(text: &str) -> Option<String> {
        parse_expression(text).map(|expression| expression.render())
    }

    #[test]
    fn parses_precedence_parentheses_and_with() {
        assert_eq!(parse("MIT OR Apache-2.0 AND BSD"), Some("MIT OR Apache-2.0 AND BSD".to_owned()));
        assert_eq!(parse("(MIT OR Apache-2.0) AND BSD"), Some("(MIT OR Apache-2.0) AND BSD".to_owned()));
        assert_eq!(parse("GPL-2.0-only with Classpath-exception-2.0"), Some("GPL-2.0-only WITH Classpath-exception-2.0".to_owned()));
        assert_eq!(parse("  (MIT)\t"), Some("MIT".to_owned()));
        assert_eq!(parse("GPL-2.0+"), Some("GPL-2.0+".to_owned()));
    }

    #[test]
    fn rejects_what_is_not_an_expression() {
        for text in ["", "   ", "MIT OR", "AND MIT", "(MIT", "MIT)", "MIT Apache", "MIT WITH", "The Apache License", "MIT WITH (x)", "()"] {
            assert_eq!(parse(text), None, "{text}");
        }
    }

    #[test]
    fn identifiers_list_every_term_left_to_right() {
        let expression = parse_expression("MIT AND (Apache-2.0 OR GPL-2.0-only WITH Classpath-exception-2.0)").unwrap();
        assert_eq!(expression.identifiers(), vec!["MIT", "Apache-2.0", "GPL-2.0-only"]);
    }

    fn normalize(entries: &[(&str, &str)]) -> Option<String> {
        let declared = DeclaredLicense::new(entries.iter().map(|(name, url)| DeclaredEntry::new(name, url)).collect());
        LicenseNormalizer::new(&FakeCatalog).normalize(&declared).map(|expression| expression.render())
    }

    #[test]
    fn normalizes_ids_aliases_urls_plus_signs_refs_and_exceptions() {
        assert_eq!(normalize(&[("apache-2.0", "")]), Some("Apache-2.0".to_owned()));
        assert_eq!(normalize(&[("The Apache Software License, Version 2.0", "")]), Some("Apache-2.0".to_owned()));
        assert_eq!(normalize(&[("Whatever", "https://www.apache.org/licenses/LICENSE-2.0")]), Some("Apache-2.0".to_owned()));
        assert_eq!(normalize(&[("GPL-2.0+", "")]), Some("GPL-2.0-or-later".to_owned()));
        assert_eq!(normalize(&[("MIT+", "")]), None);
        assert_eq!(normalize(&[("gpl-2.0-only WITH classpath-exception-2.0", "")]), Some("GPL-2.0-only WITH Classpath-exception-2.0".to_owned()));
        assert_eq!(normalize(&[("MIT WITH Unknown-exception", "")]), None);
        assert_eq!(normalize(&[("LicenseRef-Custom AND MIT", "")]), Some("LicenseRef-Custom AND MIT".to_owned()));
        assert_eq!(normalize(&[("MIT", ""), ("Apache-2.0", "")]), Some("MIT OR Apache-2.0".to_owned()));
        assert_eq!(normalize(&[("MIT", ""), ("Nope", "")]), None);
        assert_eq!(normalize(&[("", "https://nowhere")]), None);
        assert_eq!(normalize(&[("MIT OR Nope", "")]), None);
        assert_eq!(normalize(&[("Nope AND MIT", "")]), None);
    }

    fn check(settings: LicenseSettings, text: &str) -> LicenseVerdict {
        LicensePolicy::new(settings).check(&parse_expression(text).unwrap())
    }

    #[test]
    fn deny_mode_matches_patterns_case_insensitively_and_honours_exceptions() {
        let deny = LicenseSettings::defaults();
        assert_eq!(check(deny.clone(), "MIT").outcome, Outcome::Passed);
        let gpl = check(deny.clone(), "gpl-3.0-only");
        assert_eq!((gpl.outcome, gpl.entry.as_str(), gpl.license.as_str()), (Outcome::Denied, "deny GPL-*", "gpl-3.0-only"));
        assert!(check(deny.clone(), "GPL-2.0-only WITH Classpath-exception-2.0").ok());
        assert!(!check(deny.clone(), "GPL-2.0-only WITH Other-exception").ok());
        assert!(check(deny.clone(), "GPL-3.0-only OR MIT").ok());
        assert!(!check(deny.clone(), "GPL-3.0-only AND MIT").ok());
        assert_eq!(check(deny, "AGPL-1.0-only OR GPL-2.0-only").entry, "deny AGPL-*");
    }

    #[test]
    fn allow_mode_needs_every_and_term_and_one_or_term() {
        let allow = LicenseSettings { mode: Mode::Allow, patterns: vec!["MIT".to_owned(), "BSD-*".to_owned()], ..LicenseSettings::defaults() };
        assert!(check(allow.clone(), "mit").ok() && check(allow.clone(), "BSD-3-Clause").ok());
        assert!(check(allow.clone(), "MIT AND BSD-2-Clause").ok());
        assert!(!check(allow.clone(), "MIT AND ISC").ok());
        assert!(check(allow.clone(), "ISC OR MIT").ok());
        assert_eq!(check(allow, "ISC OR Zlib").license, "ISC");
    }

    #[test]
    fn patterns_are_spdx_ids_with_an_optional_star() {
        for valid in ["MIT", "GPL-*", "Apache-2.0", "LGPL-2.1-or-later", "GPL-2.0+"] {
            assert!(LicenseSettings::valid_pattern(valid), "{valid}");
        }
        for invalid in ["", "*", "-MIT", "MIT OR", "GPL-*-x", "a/b"] {
            assert!(!LicenseSettings::valid_pattern(invalid), "{invalid}");
        }
    }

    #[test]
    fn declared_licenses_describe_the_name_or_the_url() {
        let declared = DeclaredLicense::new(vec![DeclaredEntry::new(" MIT ", ""), DeclaredEntry::new("", " http://x ")]);
        assert_eq!(declared.describe(), "MIT | http://x");
        assert_eq!(LicenseLookup::missing(Reason::VersionMismatch, "d").reason.map(Reason::name), Some("VERSION_MISMATCH"));
        assert_eq!([Reason::NotInstalled, Reason::NoLicenseDeclared, Reason::Unrecognized].map(Reason::name), ["NOT_INSTALLED", "NO_LICENSE_DECLARED", "UNRECOGNIZED"]);
    }

    #[test]
    #[should_panic(expected = "at least one entry")]
    fn a_declared_license_needs_an_entry() {
        DeclaredLicense::new(Vec::new());
    }
}
