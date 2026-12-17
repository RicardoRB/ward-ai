//! The compiler's facts about a Rust project (#1248), answered from the rust-analyzer library
//! crates behind the [`TypeFacts`] port. The project is loaded once, when the first rule asks for a
//! fact, from the files Ward already read. Anything the load cannot do leaves the facts empty, so
//! the rules that need them report nothing, and the run says why.
mod layout;
mod queries;
mod workspace;

pub use queries::{CLONE_ON_COPY, DEAD_CODE, UNUSED_IMPORT};

use crate::domain::types::RustTypeFacts;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, OnceLock};
use ward_analysis_api::domain::ir::{AnalysisLanguage, SourceUnit, Span};
use ward_analysis_api::domain::port::{ProjectContext, TypeFacts};
use ward_analysis_api::domain::types::{FactKind, SpanFacts, UnitTypeFacts};

type Answers = BTreeMap<String, BTreeMap<String, SpanFacts>>;

/// The facts of #681 for types and calls, and the compiler's facts for names and `Copy`.
pub struct CompilerFacts {
    base: Arc<dyn TypeFacts>,
    project: Option<Arc<Project>>,
}

struct Project {
    texts: BTreeMap<String, String>,
    manifests: BTreeMap<String, String>,
    answers: OnceLock<Answers>,
}

impl CompilerFacts {
    /// Facts that know no project yet.
    #[must_use]
    pub fn new() -> Self {
        Self { base: Arc::new(RustTypeFacts::new()), project: None }
    }
}

impl Default for CompilerFacts {
    fn default() -> Self {
        Self::new()
    }
}

impl Project {
    fn answers(&self) -> &Answers {
        self.answers.get_or_init(|| {
            let started = std::time::Instant::now();
            let units: Vec<(&str, &str)> = self.texts.iter().map(|(p, t)| (p.as_str(), t.as_str())).collect();
            match workspace::load(&units, &self.manifests) {
                Ok(loaded) => {
                    let answers = queries::answer(&loaded, &self.texts);
                    log::debug!("event=rust_facts_loaded files={} elapsed_ms={}", units.len(), started.elapsed().as_millis());
                    answers
                }
                Err(reason) => {
                    log::info!("event=rust_facts_unavailable reason={reason} files={}", units.len());
                    Answers::new()
                }
            }
        })
    }
}

impl TypeFacts for CompilerFacts {
    fn facts_of(&self, unit: &SourceUnit, spans: &[Span], kinds: &BTreeSet<FactKind>) -> Arc<UnitTypeFacts> {
        if !kinds.contains(&FactKind::Annotations) {
            return self.base.facts_of(unit, spans, kinds);
        }
        let Some(project) = &self.project else { return Arc::new(UnitTypeFacts::default()) };
        let Some(answers) = project.answers().get(unit.path()) else { return Arc::new(UnitTypeFacts::default()) };
        let wanted: BTreeSet<String> = spans.iter().map(UnitTypeFacts::key).collect();
        Arc::new(UnitTypeFacts::new(answers.iter().filter(|(key, _)| wanted.contains(*key)).map(|(k, v)| (k.clone(), v.clone())).collect()))
    }

    fn for_project(&self, project: &ProjectContext) -> Option<Arc<dyn TypeFacts>> {
        let base = self.base.for_project(project).unwrap_or_else(|| Arc::clone(&self.base));
        let texts = project.units.iter().filter(|u| u.language() == AnalysisLanguage::Rust).map(|u| (u.path().to_owned(), u.text().to_owned())).collect();
        let manifests = project.files.iter().filter(|(path, _)| path.ends_with("Cargo.toml")).map(|(p, t)| (p.clone(), t.clone())).collect();
        let project = Project { texts, manifests, answers: OnceLock::new() };
        Some(Arc::new(Self { base, project: Some(Arc::new(project)) }))
    }

    /// Everything one file reads of another: the text of every Rust file and manifest.
    fn project_digest(&self) -> String {
        let Some(project) = &self.project else { return String::new() };
        let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
        let mut feed = |text: &str| {
            for byte in text.bytes().chain(std::iter::once(0)) {
                hash = (hash ^ u64::from(byte)).wrapping_mul(0x100_0000_01b3);
            }
        };
        project.texts.iter().chain(&project.manifests).for_each(|(path, text)| {
            feed(path);
            feed(text);
        });
        format!("{}:{hash:016x}", self.base.project_digest())
    }
}
