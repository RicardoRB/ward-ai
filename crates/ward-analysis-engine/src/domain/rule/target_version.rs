//! The target language version of a project as one number, so a rule can ask for a lowest version.
//!
//! Java, C#, TypeScript and JavaScript use the major number (`17`, `9`, Node `18`); Python, Kotlin,
//! Swift and Rust use `major * 100 + minor` (`3.9` is 309, Swift tools `5.9` is 509, Rust `1.85`
//! is 185). A Java `1.8` is 8.
use crate::domain::language;
use ward_analysis_api::domain::ir::AnalysisLanguage;

const MINOR_SCALE: u32 = 100;
/// The release a `1.x` Java version stands for.
const JAVA_LEGACY_MAJOR: u32 = 1;

/// The number of `text` (`3.9`, `17`, `1.8`, `2021.1` cut to the first two parts) for `language`,
/// or none when it does not start with a number.
#[must_use]
pub fn parse(language: AnalysisLanguage, text: &str) -> Option<u32> {
    let mut parts = text.trim().split('.').map(|part| {
        let digits: String = part
            .trim()
            .chars()
            .take_while(char::is_ascii_digit)
            .collect();
        digits.parse::<u32>().ok()
    });
    let major = parts.next()??;
    let minor = parts.next().flatten();
    Some(match language {
        AnalysisLanguage::Java if major == JAVA_LEGACY_MAJOR => minor.unwrap_or(major),
        AnalysisLanguage::Python
        | AnalysisLanguage::Kotlin
        | AnalysisLanguage::Swift
        | AnalysisLanguage::Rust => major
            .checked_mul(MINOR_SCALE)?
            .checked_add(minor.unwrap_or(0))?,
        _ => major,
    })
}

/// The languages whose rules may ask for a target version, as `ward-rules.toml` names them.
#[must_use]
pub fn languages() -> Vec<&'static str> {
    [
        AnalysisLanguage::Java,
        AnalysisLanguage::Kotlin,
        AnalysisLanguage::TypeScript,
        AnalysisLanguage::JavaScript,
        AnalysisLanguage::Python,
        AnalysisLanguage::Swift,
        AnalysisLanguage::Rust,
        AnalysisLanguage::CSharp,
    ]
    .into_iter()
    .map(language::key)
    .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_version_is_a_major_or_a_major_and_minor_by_language() {
        assert_eq!(parse(AnalysisLanguage::Java, "1.8"), Some(8));
        assert_eq!(parse(AnalysisLanguage::Java, "17"), Some(17));
        assert_eq!(parse(AnalysisLanguage::CSharp, "7.3"), Some(7));
        assert_eq!(parse(AnalysisLanguage::JavaScript, "18.12.0"), Some(18));
        assert_eq!(parse(AnalysisLanguage::Python, "3.9"), Some(309));
        assert_eq!(parse(AnalysisLanguage::Python, "3"), Some(300));
        assert_eq!(parse(AnalysisLanguage::Swift, "5.10"), Some(510));
        assert_eq!(parse(AnalysisLanguage::Rust, "1.85.0"), Some(185));
        assert_eq!(parse(AnalysisLanguage::Python, "latest"), None);
        assert_eq!(parse(AnalysisLanguage::Python, ""), None);
    }
}
