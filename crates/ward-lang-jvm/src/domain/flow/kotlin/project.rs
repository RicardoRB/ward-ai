//! The control-flow lowering of a Kotlin project: it first reads which files declare a `require` or
//! `check` of their own, which no other file of the project shows (see `asserting`).

use super::asserting::{Asserting, mentions};
use super::file_types::type_names;
use ward_analysis_api::application::sha256;
use ward_analysis_api::domain::ir::{AnalysisLanguage, SourceUnit, SyntaxNode};
use ward_analysis_api::domain::port::{ControlFlowLowering, ControlFlowResult, ProjectContext};

/// The lowering that knows the declarations of the project.
pub(super) struct KotlinProjectFlow {
    asserting: Asserting,
}

impl KotlinProjectFlow {
    pub(super) fn of(project: &ProjectContext) -> Self {
        let units: Vec<&SourceUnit> = project
            .units
            .iter()
            .filter(|unit| unit.language() == AnalysisLanguage::Kotlin && mentions(unit.text()))
            .collect();
        let mut asserting = Asserting::default();
        project.limit.map(&units, |unit| declared_by(unit, project)).into_iter().for_each(|file| asserting.add(file));
        Self { asserting }
    }
}

impl ControlFlowLowering for KotlinProjectFlow {
    fn lower(&self, unit: &SourceUnit, tree: &SyntaxNode) -> ControlFlowResult {
        super::lower_file(unit, tree, &self.asserting)
    }

    fn project_digest(&self) -> String {
        sha256(&format!("kotlin-asserts;{}", encode(&self.asserting)))
    }
}

/// What `unit` declares. The file is parsed only when the cache of the run does not hold it for its
/// text.
fn declared_by(unit: &SourceUnit, project: &ProjectContext) -> Asserting {
    let stored = project.cache.as_ref().map(|cache| (cache, sha256(&format!("kotlin-asserts-1;{};{}", env!("CARGO_PKG_VERSION"), unit.text()))));
    if let Some(known) = stored.as_ref().and_then(|(cache, key)| cache.read(key)).and_then(|text| decode(&text)) {
        return known;
    }
    let parsed = project.frontend.parse(unit);
    let found = Asserting::of_file(&parsed.tree, type_names(&parsed.tree).package());
    if let Some((cache, key)) = stored.filter(|_| parsed.diagnostics.is_empty()) {
        cache.write(&key, &encode(&found));
    }
    found
}

/// Whether a member declares one, then one line for each package.
fn encode(asserting: &Asserting) -> String {
    let packages: String = asserting.packages.iter().map(|package| format!("\n={package}")).collect();
    format!("{}{packages}", asserting.members)
}

fn decode(text: &str) -> Option<Asserting> {
    let mut lines = text.split('\n');
    let members = lines.next()?.parse().ok()?;
    let packages = lines.map(|line| line.strip_prefix('=').map(str::to_owned)).collect::<Option<_>>()?;
    Some(Asserting { packages, members })
}
