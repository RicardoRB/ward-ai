use super::*;
use crate::domain::dependency::{Dependency, DependencyRelation, DependencyScope, Ecosystem, ModuleDependencies, PackageId};
use crate::domain::project::BuildTool;
use std::cell::Cell;
use std::fs;
use std::rc::Rc;

struct Counting {
    calls: Rc<Cell<usize>>,
    fail: bool,
}

impl DependencySource for Counting {
    fn read(&self, project: &Project) -> Result<DependencyInventory, InventoryError> {
        self.calls.set(self.calls.get() + 1);
        if self.fail {
            return Err(InventoryError::new(&project.root.to_string_lossy(), "tool", "failed", "fix"));
        }
        let id = PackageId::new(Ecosystem::Maven, "g:a", "1");
        let entry = Dependency { id, relation: DependencyRelation::Direct, scope: DependencyScope::Runtime, released: true, source: "s".into(), declared_in: "d".into(), required_by: Default::default(), requested: Default::default(), configurations: Default::default(), line: 0 };
        Ok(DependencyInventory::new(vec![ModuleDependencies::new("", vec![entry])]))
    }
}

fn files(project: &Project) -> Result<Vec<PathBuf>, InventoryError> {
    Ok(vec![project.root.join("b.txt"), project.root.join("a.txt")])
}

fn scratch(label: &str) -> Project {
    let root = std::env::temp_dir().join(format!("ward-resolving-{label}-{}", std::process::id()));
    ward_analysis_api::domain::best_effort::best_effort("temp-dir-removal-failed", fs::remove_dir_all(&root));
    fs::create_dir_all(&root).unwrap();
    fs::write(root.join("a.txt"), "a").unwrap();
    fs::write(root.join("b.txt"), "b").unwrap();
    Project::new(root, BuildTool::Maven, false)
}

fn source(fail: bool, build_files: BuildFiles) -> (ResolvingDependencySource, Rc<Cell<usize>>) {
    let calls = Rc::new(Cell::new(0));
    (ResolvingDependencySource::new(Box::new(Counting { calls: Rc::clone(&calls), fail }), build_files, "tool:1"), calls)
}

fn stored_file(project: &Project) -> PathBuf {
    let directory = project.root.join(".ward/cache/dependencies");
    fs::read_dir(directory).unwrap().filter_map(Result::ok).map(|entry| entry.path()).find(|path| path.extension().is_some_and(|ext| ext == "json")).unwrap()
}

#[test]
fn the_second_read_comes_from_the_stored_graph_until_a_build_file_changes() {
    let project = scratch("hit");
    let (source, calls) = source(false, files);
    let first = source.read(&project).unwrap();
    assert_eq!((source.read(&project).unwrap(), calls.get()), (first, 1));
    fs::write(project.root.join("a.txt"), "changed").unwrap();
    source.read(&project).unwrap();
    assert_eq!(calls.get(), 2);
    ward_analysis_api::domain::best_effort::best_effort("temp-dir-removal-failed", fs::remove_dir_all(&project.root));
}

#[test]
fn the_identity_of_the_tool_is_part_of_the_key() {
    let project = scratch("identity");
    let (one, calls) = source(false, files);
    one.read(&project).unwrap();
    let other = ResolvingDependencySource::new(Box::new(Counting { calls: Rc::clone(&calls), fail: false }), files, "tool:2");
    other.read(&project).unwrap();
    assert_eq!(calls.get(), 2);
    ward_analysis_api::domain::best_effort::best_effort("temp-dir-removal-failed", fs::remove_dir_all(&project.root));
}

#[test]
fn a_stale_or_damaged_graph_is_resolved_again_and_replaced() {
    let project = scratch("stale");
    let (source, calls) = source(false, files);
    source.read(&project).unwrap();
    let file = stored_file(&project);
    let old = SystemTime::now() - FRESHNESS - Duration::from_secs(60);
    fs::File::options().write(true).open(&file).unwrap().set_modified(old).unwrap();
    source.read(&project).unwrap();
    assert_eq!(calls.get(), 2);
    fs::write(&file, "{ damaged").unwrap();
    source.read(&project).unwrap();
    assert_eq!(calls.get(), 3);
    assert!(stored::decode(&fs::read_to_string(&file).unwrap()).is_some());
    ward_analysis_api::domain::best_effort::best_effort("temp-dir-removal-failed", fs::remove_dir_all(&project.root));
}

#[test]
fn a_failed_resolution_is_not_stored_and_unreadable_build_files_are_named() {
    let project = scratch("fail");
    let (failing, calls) = source(true, files);
    assert_eq!(failing.read(&project).unwrap_err().reason, "failed");
    assert_eq!(failing.read(&project).unwrap_err().reason, "failed");
    assert_eq!(calls.get(), 2);
    assert!(!project.root.join(".ward").exists());
    fs::remove_file(project.root.join("a.txt")).unwrap();
    let error = failing.read(&project).unwrap_err();
    assert_eq!((error.subject.as_str(), error.reason.as_str()), ("build files", "they cannot be read"));
    let (listing, _) = source(false, |project| Err(InventoryError::new(&project.root.to_string_lossy(), "pom.xml", "bad", "fix")));
    assert_eq!(listing.read(&project).unwrap_err().reason, "bad");
    ward_analysis_api::domain::best_effort::best_effort("temp-dir-removal-failed", fs::remove_dir_all(&project.root));
}

#[test]
fn a_cache_that_cannot_be_written_does_not_change_the_result() {
    let project = scratch("blocked");
    fs::write(project.root.join(".ward"), "a file where the folder should go").unwrap();
    let (source, calls) = source(false, files);
    assert_eq!(source.read(&project).unwrap().entry_count(), 1);
    assert_eq!(calls.get(), 1);
    ward_analysis_api::domain::best_effort::best_effort("temp-dir-removal-failed", fs::remove_dir_all(&project.root));
}
