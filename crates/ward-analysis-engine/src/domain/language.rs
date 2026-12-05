//! The names of the languages as rule files and `ward-rules.toml` write them.
use ward_analysis_api::domain::ir::AnalysisLanguage;

const ALL: [AnalysisLanguage; 10] = [
    AnalysisLanguage::Java,
    AnalysisLanguage::Kotlin,
    AnalysisLanguage::TypeScript,
    AnalysisLanguage::JavaScript,
    AnalysisLanguage::Python,
    AnalysisLanguage::Swift,
    AnalysisLanguage::Rust,
    AnalysisLanguage::CSharp,
    AnalysisLanguage::OpenApi,
    AnalysisLanguage::Android,
];

/// Every language, in the order of the Java enum.
#[must_use]
pub const fn all() -> [AnalysisLanguage; 10] {
    ALL
}

/// The lowercase name: `java`, `typescript`, `csharp`, `openapi`.
#[must_use]
pub const fn key(language: AnalysisLanguage) -> &'static str {
    match language {
        AnalysisLanguage::Java => "java",
        AnalysisLanguage::Kotlin => "kotlin",
        AnalysisLanguage::TypeScript => "typescript",
        AnalysisLanguage::JavaScript => "javascript",
        AnalysisLanguage::Python => "python",
        AnalysisLanguage::Swift => "swift",
        AnalysisLanguage::Rust => "rust",
        AnalysisLanguage::CSharp => "csharp",
        AnalysisLanguage::OpenApi => "openapi",
        AnalysisLanguage::Android => "android",
    }
}

/// The language a name denotes, whatever its case.
#[must_use]
pub fn by_key(name: &str) -> Option<AnalysisLanguage> {
    let lower = name.to_ascii_lowercase();
    ALL.into_iter().find(|language| key(*language) == lower)
}
