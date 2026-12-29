//! Builds the rust-analyzer database of a project from the texts Ward already holds, in memory.
//! The project's own files never come from disk; the standard library sources do, from the
//! toolchain's `rust-src`, and when they are absent the database has no `core` and every fact that
//! needs a std type is unknown. No build script runs and no procedural macro is loaded.
use super::layout::{Package, packages};
use super::roots::Roots;
use ra_ap_ide_db::{ChangeWithProcMacros, FxHashMap, RootDatabase, base_db::{SourceRoot, target::{Arch, TargetData}}};
use ra_ap_paths::{AbsPathBuf, Utf8PathBuf};
use ra_ap_project_model::{
    ProjectWorkspace, ProjectWorkspaceKind, RustSourceWorkspaceConfig, Sysroot,
    project_json::{ProjectJson, ProjectJsonData},
};
use ra_ap_vfs::{FileId, Vfs, VfsPath, file_set::FileSet};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// Where the project lives in the in-memory file system. It must be an absolute path of the host:
/// on Windows that needs a drive, or the path types of the analysis libraries panic.
#[cfg(not(windows))]
const ROOT: &str = "/ward-project";
#[cfg(windows)]
const ROOT: &str = "C:/ward-project";

/// A loaded project: the database and the file of every unit by its path.
pub(super) struct Loaded {
    pub db: RootDatabase,
    pub files: BTreeMap<String, FileId>,
}

/// The directory of the standard library sources (`.../lib/rustlib/src/rust/library`), found
/// through the toolchain that `rustc` names. This starts one `rustc` process.
pub(super) fn library_directory() -> Option<(PathBuf, PathBuf)> {
    let output = std::process::Command::new("rustc").args(["--print", "sysroot"]).output().ok()?;
    let sysroot = PathBuf::from(String::from_utf8(output.stdout).ok()?.trim());
    let library = sysroot.join("lib/rustlib/src/rust/library");
    library.join("core/src/lib.rs").is_file().then_some((sysroot, library))
}

fn abs(path: &str) -> AbsPathBuf {
    AbsPathBuf::assert(Utf8PathBuf::from(path))
}

/// The cfg atoms of the host, as `rustc --print cfg` would print them for it.
fn host_cfg() -> Vec<String> {
    let mut cfg: Vec<String> = ["debug_assertions", "panic=\"unwind\"", "target_endian=\"little\"", "target_pointer_width=\"64\"", "overflow_checks"]
        .map(str::to_owned)
        .into();
    let os = std::env::consts::OS;
    cfg.push(format!("target_os=\"{os}\""));
    cfg.push(format!("target_arch=\"{}\"", std::env::consts::ARCH));
    cfg.push(format!("target_family=\"{}\"", std::env::consts::FAMILY));
    cfg.push(std::env::consts::FAMILY.to_owned());
    cfg.extend(["8", "16", "32", "64", "ptr"].map(|width| format!("target_has_atomic=\"{width}\"")));
    cfg
}

/// The LLVM data layout of the host, which the analyzer reads the sizes of integers and pointers from
/// (the length of an array type is a constant it evaluates with them); none for a host not listed.
fn data_layout() -> Option<&'static str> {
    match (std::env::consts::ARCH, std::env::consts::OS) {
        ("aarch64", "macos") => Some("e-m:o-i64:64-i128:128-n32:64-S128-Fn32"),
        ("x86_64", "macos") => Some("e-m:o-i64:64-i128:128-f80:128-n8:16:32:64-S128"),
        ("aarch64", "linux") => Some("e-m:e-i8:8:32-i16:16:32-i64:64-i128:128-n32:64-S128-Fn32"),
        ("x86_64", "linux") => Some("e-m:e-p270:32:32-p271:32:32-p272:64:64-i64:64-i128:128-f80:128-n8:16:32:64-S128"),
        ("x86_64", "windows") => Some("e-m:w-p270:32:32-p271:32:32-p272:64:64-i64:64-i128:128-f80:128-n8:16:32:64-S128"),
        ("aarch64", "windows") => Some("e-m:w-p:64:64-i32:32-i64:64-i128:128-n32:64-S128-Fn32"),
        _ => None,
    }
}

fn sysroot_json(library: &Path) -> serde_json::Value {
    let crate_of = |name: &str, deps: &[usize]| {
        serde_json::json!({
            "display_name": name,
            "root_module": format!("{name}/src/lib.rs"),
            "edition": "2024",
            "cfg": host_cfg(),
            "deps": deps.iter().map(|d| {
                let name = ["core", "alloc"][*d];
                serde_json::json!({"crate": d, "name": name})
            }).collect::<Vec<_>>(),
            "is_workspace_member": false,
        })
    };
    serde_json::json!({
        "sysroot_src": library.to_string_lossy(),
        "crates": [crate_of("core", &[]), crate_of("alloc", &[0]), crate_of("std", &[0, 1])],
    })
}

fn project_json(root_files: &[(String, &Package)], all: &[Package]) -> serde_json::Value {
    let mut crates = Vec::new();
    let mut lib_index: BTreeMap<String, usize> = BTreeMap::new();
    let order = root_files.iter().filter(|(file, _)| file.ends_with("lib.rs")).chain(root_files.iter().filter(|(file, _)| !file.ends_with("lib.rs")));
    for (file, package) in order {
        let own_lib = lib_index.get(&package.directory).copied();
        let deps: Vec<serde_json::Value> = package
            .dependencies
            .iter()
            .filter_map(|(name, directory)| Some(serde_json::json!({"crate": lib_index.get(directory)?, "name": name})))
            .chain(own_lib.filter(|_| !file.ends_with("lib.rs")).map(|lib| serde_json::json!({"crate": lib, "name": package.name})))
            .collect();
        if file.ends_with("lib.rs") {
            lib_index.insert(package.directory.clone(), crates.len());
        }
        crates.push(serde_json::json!({
            "display_name": package.name,
            "root_module": format!("{ROOT}/{file}"),
            "edition": package.edition,
            "deps": deps,
            "cfg": host_cfg(),
            "is_workspace_member": true,
            "env": {"CARGO_PKG_NAME": package.name, "CARGO_CRATE_NAME": package.name, "CARGO_PKG_VERSION": "0.0.0", "CARGO_MANIFEST_DIR": format!("{ROOT}/{}", package.directory)},
        }));
    }
    let _ = all;
    serde_json::json!({"crates": crates})
}

fn read_library_files(vfs: &mut Vfs, library: &Path) {
    for krate in ["core", "alloc", "std"] {
        let mut stack = vec![library.join(krate).join("src")];
        while let Some(directory) = stack.pop() {
            let Ok(entries) = std::fs::read_dir(&directory) else { continue };
            for entry in entries.flatten() {
                let path = entry.path();
                if path.is_dir() {
                    stack.push(path);
                } else if path.extension().is_some_and(|e| e == "rs")
                    && let Ok(bytes) = std::fs::read(&path)
                {
                    vfs.set_file_contents(VfsPath::new_real_path(path.to_string_lossy().into_owned()), Some(bytes));
                }
            }
        }
    }
}

/// One source root for each group of the project's packages (see [`Roots`]), then one for the
/// standard library and one for any other file.
fn source_roots(vfs: &Vfs, files: &BTreeMap<String, FileId>, groups: &Roots, library: &VfsPath) -> Vec<SourceRoot> {
    let project: BTreeMap<FileId, usize> = files.iter().map(|(path, file)| (*file, groups.of_file(path))).collect();
    let own = groups.count();
    let mut sets = vec![FileSet::default(); own + 2];
    for (file, path) in vfs.iter() {
        let set = project.get(&file).copied().unwrap_or_else(|| own + usize::from(!path.starts_with(library)));
        sets[set].insert(file, path.clone());
    }
    sets.into_iter().enumerate().map(|(set, files)| if set < own { SourceRoot::new_local(files) } else { SourceRoot::new_library(files) }).collect()
}

/// The database of the project whose Rust files are `units` (path, text) and whose other files
/// are `manifests`; the reason when it cannot be built.
pub(super) fn load(units: &[(&str, &str)], manifests: &BTreeMap<String, String>, library: Option<&(PathBuf, PathBuf)>) -> Result<Loaded, &'static str> {
    let all = packages(manifests);
    let present: BTreeMap<&str, &str> = units.iter().copied().collect();
    let mut roots: Vec<(String, &Package)> = Vec::new();
    for package in &all {
        let prefix = if package.directory.is_empty() { String::new() } else { format!("{}/", package.directory) };
        for root in ["src/lib.rs", "src/main.rs"] {
            let file = format!("{prefix}{root}");
            if present.contains_key(file.as_str()) {
                roots.push((file, package));
            }
        }
    }
    if roots.is_empty() {
        return Err("no-crate-root");
    }
    let (sysroot_dir, library) = library.cloned().ok_or("rust-src-missing")?;
    let mut vfs = Vfs::default();
    for (path, text) in units {
        vfs.set_file_contents(VfsPath::from(abs(&format!("{ROOT}/{path}"))), Some(text.as_bytes().to_vec()));
    }
    read_library_files(&mut vfs, &library);

    let sysroot_data: ProjectJsonData = serde_json::from_value(sysroot_json(&library)).map_err(|_| "sysroot-json")?;
    let library_abs = AbsPathBuf::assert(Utf8PathBuf::from(library.to_string_lossy().into_owned()));
    let mut sysroot = Sysroot::new(Some(AbsPathBuf::assert(Utf8PathBuf::from(sysroot_dir.to_string_lossy().into_owned()))), Some(library_abs.clone()));
    let loaded = sysroot.load_workspace(&RustSourceWorkspaceConfig::Json(ProjectJson::new(None, &library_abs, sysroot_data)), true, &|_| ()).ok_or("sysroot-load")?;
    sysroot.set_workspace(loaded);
    let data: ProjectJsonData = serde_json::from_value(project_json(&roots, &all)).map_err(|_| "project-json")?;
    let project = ProjectJson::new(None, &abs(ROOT), data);
    let workspace = ProjectWorkspace {
        kind: ProjectWorkspaceKind::Json(project),
        sysroot,
        rustc_cfg: Vec::new(),
        toolchain: None,
        target: data_layout().map(|layout| TargetData { data_layout: layout.into(), arch: Arch::Other }).ok_or_else(|| "no-target-data".into()),
        cfg_overrides: Default::default(),
        extra_includes: Vec::new(),
        set_test: false,
    };
    let (graph, proc_macros) = workspace.to_crate_graph(
        &mut |path| {
            let path = VfsPath::from(path.to_path_buf());
            if vfs.file_id(&path).is_none() {
                let bytes = std::fs::read(path.as_path()?.as_ref() as &std::path::Path).ok();
                vfs.set_file_contents(path.clone(), bytes);
            }
            vfs.file_id(&path).map(|(id, _)| id)
        },
        &FxHashMap::default(),
    );
    let _ = proc_macros;
    let mut change = ChangeWithProcMacros::default();
    let files: BTreeMap<String, FileId> = units
        .iter()
        .filter_map(|(path, _)| Some(((*path).to_owned(), vfs.file_id(&VfsPath::from(abs(&format!("{ROOT}/{path}"))))?.0)))
        .collect();
    for (_, changed) in vfs.take_changes() {
        if let ra_ap_vfs::Change::Create(contents, _) | ra_ap_vfs::Change::Modify(contents, _) = changed.change {
            let text = match contents {
                ra_ap_vfs::FileContents::Text { text, .. } => Some(text),
                ra_ap_vfs::FileContents::Binary(_) => None,
            };
            change.change_file(changed.file_id, text);
        }
    }
    change.set_roots(source_roots(&vfs, &files, &Roots::of(units, &all), &VfsPath::from(library_abs)));
    change.set_crate_graph(graph);
    change.set_proc_macros(Default::default());
    let mut db = RootDatabase::new(None);
    db.enable_proc_attr_macros();
    db.apply_change(change);
    Ok(Loaded { db, files })
}
