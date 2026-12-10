//! Reads the build files of a project and of every member its build files list.

use crate::domain::build_policy::{BuildFileError, BuildFiles, BuildModel, BuildModelReader};
use std::collections::{HashSet, VecDeque};
use std::path::Path;

pub struct FileSystemBuildFiles {
    readers: Vec<Box<dyn BuildModelReader>>,
}

impl FileSystemBuildFiles {
    pub fn new(readers: Vec<Box<dyn BuildModelReader>>) -> FileSystemBuildFiles {
        FileSystemBuildFiles { readers }
    }
}

impl BuildFiles for FileSystemBuildFiles {
    fn read(&self, root: &Path) -> Result<BuildModel, BuildFileError> {
        let mut directories: Vec<String> = Vec::new();
        let mut seen: HashSet<String> = HashSet::new();
        let mut pending: VecDeque<String> = VecDeque::from([String::new()]);
        while let Some(directory) = pending.pop_front() {
            if !seen.insert(directory.clone()) {
                continue;
            }
            for reader in &self.readers {
                pending.extend(reader.modules(root, &directory)?);
            }
            directories.push(directory);
        }
        log::debug!("event=build-files directories={}", directories.len());
        let mut model = BuildModel::default();
        for directory in &directories {
            for reader in &self.readers {
                model = model.plus(reader.read(root, directory)?);
            }
        }
        Ok(model)
    }
}
