//! Test support of the dependency sources: a project written to a scratch folder for one read.

use crate::domain::project::{BuildTool, Project};
use std::fs;
use std::sync::atomic::{AtomicUsize, Ordering};

/// Writes `files` (`path`, `content`) to a new folder named after `prefix`, reads it as a project
/// of `tool` with `read`, removes the folder and gives what `read` returned.
pub(super) fn read_scratch<T>(prefix: &str, tool: BuildTool, files: &[(&str, &str)], read: impl FnOnce(&Project) -> T) -> T {
    static NEXT: AtomicUsize = AtomicUsize::new(0);
    let root = std::env::temp_dir().join(format!("ward-{prefix}-{}-{}", std::process::id(), NEXT.fetch_add(1, Ordering::SeqCst)));
    if root.exists() {
        fs::remove_dir_all(&root).expect("clean");
    }
    fs::create_dir_all(&root).unwrap();
    for (name, content) in files {
        fs::create_dir_all(root.join(name).parent().unwrap()).unwrap();
        fs::write(root.join(name), content).unwrap();
    }
    let result = read(&Project::new(root.clone(), tool, false));
    fs::remove_dir_all(&root).expect("cleanup");
    result
}
