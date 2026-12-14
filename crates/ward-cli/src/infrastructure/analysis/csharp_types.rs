//! The native type facts of C#, read from the source of the project alone. The facts know no file
//! until the engine gives them the project, so the adapter opens nothing here.

use crate::application::analysis::{LanguageTypeFacts, TypeFactsAdapters};
use std::path::Path;
use std::sync::Arc;
use ward_analysis_api::application::CachedTypeFacts;
use ward_analysis_api::domain::ir::AnalysisLanguage;
use ward_lang_csharp::domain::types::CSharpTypeFacts;

/// The C# facts of a project, cached by file text and project digest.
pub struct CSharpTypeFactsAdapters;

impl TypeFactsAdapters for CSharpTypeFactsAdapters {
    fn for_project(&self, _root: &Path) -> Vec<LanguageTypeFacts> {
        log::debug!("event=csharp-types");
        vec![(AnalysisLanguage::CSharp, Arc::new(CachedTypeFacts::new(Arc::new(CSharpTypeFacts::new()), "")))]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;
    use ward_analysis_api::domain::ir::{SourceUnit, Span};
    use ward_analysis_api::domain::port::{LanguageFrontend, ProjectContext};
    use ward_analysis_api::domain::types::FactKind;
    use ward_frontend::infrastructure::csharp::CSharpFrontend;

    #[test]
    fn the_facts_answer_nothing_until_the_project_is_known_and_then_name_its_types() {
        let facts = CSharpTypeFactsAdapters.for_project(Path::new(".")).remove(0).1;
        let text = "namespace N { class A { } class B { A a; } }";
        let unit = SourceUnit::new("a.cs", AnalysisLanguage::CSharp, text).expect("unit");
        let span = Span::from_byte_range(text, 36..37).expect("span");
        let kinds = BTreeSet::from([FactKind::Type]);
        assert!(facts.facts_of(&unit, &[span], &kinds).is_empty());
        assert_eq!(facts.project_digest(), "");
        let project = ProjectContext { units: vec![unit.clone()], files: Default::default(), frontend: Arc::new(CSharpFrontend) as Arc<dyn LanguageFrontend> };
        let known = facts.for_project(&project).expect("the facts know the project");
        assert_ne!(known.project_digest(), "");
        assert_eq!(known.facts_of(&unit, &[span], &kinds).type_of(&span).map(|ty| ty.name.as_str()), Some("N.A"));
    }
}
