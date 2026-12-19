//! The complexity of each function, measured as the `crap` gate measures it.

use crate::application::analysis::SourceUnits;
use crate::application::hotspots::ProjectComplexity;
use crate::domain::hotspots::FunctionComplexity;
use crate::infrastructure::analysis::ProjectSources;
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::rc::Rc;
use ward_native_gates::application::coverage::{FunctionMeasures, SourceListing};

pub struct SourceComplexity {
    sources: ProjectSources,
}

impl SourceComplexity {
    pub fn new(units: Rc<dyn SourceUnits>) -> SourceComplexity {
        SourceComplexity { sources: ProjectSources::new(units) }
    }
}

impl ProjectComplexity for SourceComplexity {
    fn complexities(&self, directory: &Path, paths: &BTreeSet<String>) -> BTreeMap<String, Vec<FunctionComplexity>> {
        let mut found = BTreeMap::new();
        // The listing skips build output, ignored, generated and minified files.
        for file in self.sources.sources(directory).into_iter().filter(|file| paths.contains(&file.path)) {
            match self.sources.functions(&file) {
                Ok(Some(functions)) => {
                    found.insert(file.path, functions.iter().map(|function| FunctionComplexity { line: function.start_line, complexity: function.complexity }).collect());
                }
                Ok(None) => {}
                Err(reason) => log::debug!("event=hotspot-file-skipped reason={reason}"),
            }
        }
        found
    }
}
