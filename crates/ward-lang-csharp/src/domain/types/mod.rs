//! The type facts of C# files, read from the source of the project alone: the types it declares
//! with their namespaces, usings, partial parts, base lists and members, and the declared types
//! of the locals, parameters, fields and properties that name them. A type the project does not
//! declare, a call and every other expression are unknown, and a rule that needs them reports
//! nothing.

mod expr;
mod members;
mod model;
mod read;
mod resolve;
mod typer;

use read::Declared;
use resolve::Index;
use std::collections::{BTreeSet, HashMap};
use std::sync::{Arc, Mutex, PoisonError};
use ward_analysis_api::domain::ir::{AnalysisLanguage, SourceUnit, Span};
use ward_analysis_api::domain::port::{LanguageFrontend, ProjectContext, TypeFacts};
use ward_analysis_api::domain::types::{FactKind, SpanFacts, UnitTypeFacts};

type Table = Arc<HashMap<String, SpanFacts>>;

struct Project {
    index: Index,
    /// Parses a file again when its facts are asked for: the trees of a project are not kept.
    frontend: Arc<dyn LanguageFrontend>,
    tables: Mutex<HashMap<String, Table>>,
}

/// The C# type facts: none until [`TypeFacts::for_project`] gives the project.
#[derive(Default)]
pub struct CSharpTypeFacts {
    project: Option<Project>,
}

impl CSharpTypeFacts {
    /// Facts that know no file yet.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// The facts of the C# files among `units`, which `frontend` parses.
    #[must_use]
    pub fn of(units: &[SourceUnit], frontend: Arc<dyn LanguageFrontend>) -> Self {
        let mut declared = Declared::default();
        for unit in units.iter().filter(|unit| unit.language() == AnalysisLanguage::CSharp) {
            declared.read_file(unit.path(), &frontend.parse(unit).tree);
        }
        Self { project: Some(Project { index: Index::build(declared), frontend, tables: Mutex::new(HashMap::new()) }) }
    }
}

impl Project {
    fn table(&self, unit: &SourceUnit) -> Option<Table> {
        let path = unit.path();
        if !self.index.has_file(path) {
            return None;
        }
        if let Some(known) = self.tables.lock().unwrap_or_else(PoisonError::into_inner).get(path) {
            return Some(Arc::clone(known));
        }
        let built: Table = Arc::new(typer::facts_of_file(&self.index, path, &self.frontend.parse(unit).tree));
        self.tables.lock().unwrap_or_else(PoisonError::into_inner).insert(path.to_owned(), Arc::clone(&built));
        Some(built)
    }
}

impl TypeFacts for CSharpTypeFacts {
    fn facts_of(&self, unit: &SourceUnit, spans: &[Span], kinds: &BTreeSet<FactKind>) -> Arc<UnitTypeFacts> {
        let Some(table) = self.project.as_ref().and_then(|project| project.table(unit)) else {
            return Arc::new(UnitTypeFacts::default());
        };
        let wanted: BTreeSet<String> = spans.iter().map(UnitTypeFacts::key).collect();
        let answers = wanted
            .into_iter()
            .filter_map(|key| {
                let known = table.get(&key)?;
                let facts = SpanFacts {
                    ty: known.ty.clone().filter(|_| kinds.contains(&FactKind::Type)),
                    shape: known.shape.clone().filter(|_| kinds.contains(&FactKind::Shape)),
                    members: known.members.clone().filter(|_| kinds.contains(&FactKind::Members)),
                    ..SpanFacts::default()
                };
                (facts != SpanFacts::default()).then_some((key, facts))
            })
            .collect();
        Arc::new(UnitTypeFacts::new(answers))
    }

    fn for_project(&self, project: &ProjectContext) -> Option<Arc<dyn TypeFacts>> {
        Some(Arc::new(Self::of(&project.units, Arc::clone(&project.frontend))))
    }

    fn project_digest(&self) -> String {
        self.project.as_ref().map(|project| project.index.digest()).unwrap_or_default()
    }
}
