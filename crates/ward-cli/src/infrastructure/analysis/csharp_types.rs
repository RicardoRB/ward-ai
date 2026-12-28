//! The native type facts of C#, read from the source of the project and from what its `.csproj`
//! files say about the frameworks and the implicit usings. The facts know no file until the
//! engine gives them the project.

use crate::application::analysis::{LanguageTypeFacts, TypeFactsAdapters};
use crate::infrastructure::project::dotnet_project_settings;
use std::path::Path;
use std::sync::Arc;
use ward_analysis_api::application::CachedTypeFacts;
use ward_analysis_api::domain::ir::AnalysisLanguage;
use ward_lang_csharp::domain::types::{CSharpTypeFacts, DeclarationEntries};

/// The C# facts of a project, cached by file text and project digest, which keep what each file
/// declares in the cache of the run.
pub struct CSharpTypeFactsAdapters {
    entries: Arc<dyn DeclarationEntries>,
}

impl CSharpTypeFactsAdapters {
    /// The facts that keep their entries as `entries` says.
    #[must_use]
    pub fn new(entries: Arc<dyn DeclarationEntries>) -> Self {
        Self { entries }
    }
}

impl TypeFactsAdapters for CSharpTypeFactsAdapters {
    /// What the project settings are read from.
    fn configuration_files(&self) -> &'static [&'static str] {
        &["*.csproj", "Directory.Build.props"]
    }

    fn languages(&self) -> &'static [AnalysisLanguage] {
        &[AnalysisLanguage::CSharp]
    }

    fn for_project(&self, root: &Path) -> Vec<LanguageTypeFacts> {
        let settings = dotnet_project_settings(root);
        let key = format!("{settings:?}");
        let facts = CSharpTypeFacts::with_settings(settings).with_declaration_entries(Arc::clone(&self.entries));
        vec![(AnalysisLanguage::CSharp, Arc::new(CachedTypeFacts::new(Arc::new(facts), key)))]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ward_lang_csharp::application::type_declarations::StoredDeclarations;

    fn adapters() -> CSharpTypeFactsAdapters {
        CSharpTypeFactsAdapters::new(Arc::new(StoredDeclarations::new("1")))
    }

    #[test]
    fn the_adapter_answers_for_csharp_alone() {
        assert_eq!(adapters().languages(), [AnalysisLanguage::CSharp]);
        let facts = adapters().for_project(Path::new("."));
        assert_eq!(facts.iter().map(|(language, _)| *language).collect::<Vec<_>>(), [AnalysisLanguage::CSharp]);
    }
    use std::collections::BTreeSet;
    use ward_analysis_api::domain::ir::{SourceUnit, Span};
    use ward_analysis_api::domain::port::{LanguageFrontend, ProjectContext, WorkLimit};
    use ward_analysis_api::domain::types::FactKind;
    use ward_frontend::infrastructure::csharp::CSharpFrontend;

    #[test]
    fn the_facts_answer_nothing_until_the_project_is_known_and_then_name_its_types() {
        let facts = adapters().for_project(Path::new(".")).remove(0).1;
        let text = "namespace N { class A { } class B { A a; } }";
        let unit = SourceUnit::new("a.cs", AnalysisLanguage::CSharp, text).expect("unit");
        let span = Span::from_byte_range(text, 36..37).expect("span");
        let kinds = BTreeSet::from([FactKind::Type]);
        assert!(facts.facts_of(&unit, &[span], &kinds).is_empty());
        assert_eq!(facts.project_digest(), "");
        let project = ProjectContext::new(vec![unit.clone()], Default::default(), Arc::new(CSharpFrontend) as Arc<dyn LanguageFrontend>, Arc::new(WorkLimit::serial()));
        let known = facts.for_project(&project).expect("the facts know the project");
        assert_ne!(known.project_digest(), "");
        assert_eq!(known.facts_of(&unit, &[span], &kinds).type_of(&span).map(|ty| ty.name.as_str()), Some("N.A"));
    }

    #[test]
    fn the_project_file_gives_the_implicit_usings_and_the_framework_to_the_facts() {
        let root = std::env::temp_dir().join(format!("ward-csharp-types-{}", std::process::id()));
        let app = root.join("src/App");
        std::fs::create_dir_all(&app).expect("folder");
        std::fs::write(app.join("App.csproj"), "<Project Sdk=\"Microsoft.NET.Sdk\"><PropertyGroup><TargetFramework>net8.0</TargetFramework><ImplicitUsings>enable</ImplicitUsings></PropertyGroup></Project>").expect("project");
        let facts = adapters().for_project(&root).remove(0).1;
        let text = "class A { List<int> l; }";
        let unit = SourceUnit::new("src/App/A.cs", AnalysisLanguage::CSharp, text).expect("unit");
        let span = Span::from_byte_range(text, 10..19).expect("span");
        let project = ProjectContext::new(vec![unit.clone()], Default::default(), Arc::new(CSharpFrontend) as Arc<dyn LanguageFrontend>, Arc::new(WorkLimit::serial()));
        let known = facts.for_project(&project).expect("the facts know the project");
        let kinds = BTreeSet::from([FactKind::Type]);
        assert_eq!(known.facts_of(&unit, &[span], &kinds).type_of(&span).map(|ty| ty.name.as_str()), Some("System.Collections.Generic.List"));
        std::fs::remove_dir_all(&root).expect("clean up");
    }
}
