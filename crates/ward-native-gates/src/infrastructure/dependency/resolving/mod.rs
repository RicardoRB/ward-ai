//! Keeps the graph a build tool resolved under `.ward/cache/dependencies/`, keyed by the content
//! of every build file that can change it, the stored format and the identity of the resolution
//! tool. A stored graph that is missing, stale (older than a day), damaged or of another format is
//! replaced by resolving again and never changes the inventory returned.

mod stored;

use crate::domain::dependency::{DependencyInventory, DependencySource, InventoryError};
use crate::domain::project::Project;
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

/// How long a stored graph is reused, so dynamic and snapshot versions are resolved again daily.
pub const FRESHNESS: Duration = Duration::from_secs(24 * 60 * 60);
const DIRECTORY: [&str; 3] = [".ward", "cache", "dependencies"];

/// Lists the files that can change the graph, as absolute paths.
pub type BuildFiles = fn(&Project) -> Result<Vec<PathBuf>, InventoryError>;

pub struct ResolvingDependencySource {
    tool: Box<dyn DependencySource>,
    build_files: BuildFiles,
    identity: String,
    freshness: Duration,
}

impl ResolvingDependencySource {
    /// `identity` names the resolution tool and its version; it is part of the key.
    pub fn new(tool: Box<dyn DependencySource>, build_files: BuildFiles, identity: &str) -> ResolvingDependencySource {
        ResolvingDependencySource { tool, build_files, identity: identity.to_owned(), freshness: FRESHNESS }
    }

    fn key(&self, project: &Project) -> Result<String, InventoryError> {
        let unreadable = || InventoryError::new(&project.root.to_string_lossy(), "build files", "they cannot be read", "check their permissions");
        let mut files = (self.build_files)(project)?;
        files.sort();
        let mut digest = Sha256::new();
        digest.update(format!("{}\n{}\n", stored::FORMAT, self.identity).as_bytes());
        for file in files {
            let name = file.strip_prefix(&project.root).unwrap_or(&file).to_string_lossy().replace('\\', "/");
            digest.update(name.as_bytes());
            digest.update([0]);
            digest.update(std::fs::read(&file).map_err(|_| unreadable())?);
            digest.update([0]);
        }
        Ok(digest.finalize().iter().map(|byte| format!("{byte:02x}")).collect())
    }

    fn load(&self, file: &Path) -> Option<String> {
        let written = std::fs::metadata(file).ok()?.modified().ok()?;
        if SystemTime::now().duration_since(written).is_ok_and(|age| age > self.freshness) {
            log::debug!("event=dependency-cache result=stale");
            return None;
        }
        std::fs::read_to_string(file).ok()
    }
}

impl DependencySource for ResolvingDependencySource {
    fn read(&self, project: &Project) -> Result<DependencyInventory, InventoryError> {
        let directory = DIRECTORY.iter().fold(project.root.clone(), |path, part| path.join(part));
        let file = directory.join(format!("{}.json", self.key(project)?));
        match self.load(&file) {
            Some(text) => match stored::decode(&text) {
                Some(inventory) => {
                    log::debug!("event=dependency-cache result=hit modules={}", inventory.modules.len());
                    return Ok(inventory);
                }
                None => log::warn!("event=dependency-cache result=discarded reason=invalid"),
            },
            None => log::debug!("event=dependency-cache result=miss"),
        }
        let inventory = self.tool.read(project)?;
        store(&directory, &file, &stored::encode(&inventory));
        Ok(inventory)
    }
}

/// Writes to a temporary file that is then moved into place; a failure only costs the cache.
fn store(directory: &Path, file: &Path, text: &str) {
    let temporary = directory.join(format!("graph-{}.tmp", std::process::id()));
    let written = std::fs::create_dir_all(directory).and_then(|()| std::fs::write(&temporary, text)).and_then(|()| std::fs::rename(&temporary, file));
    if written.is_err() {
        if let Err(error) = std::fs::remove_file(&temporary) {
            log::debug!("event=dependency-cache result=temporary-kept error={error}");
        }
        log::warn!("event=dependency-cache result=not-written");
    }
}

#[cfg(test)]
mod tests;
