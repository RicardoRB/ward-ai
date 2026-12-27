//! The library classes of a project's classpath: the class files of its jars and directories,
//! behind the JDK image, as one [`JvmLibrary`]. An entry that cannot be read holds no class.
use crate::domain::types::JvmLibrary;
use std::collections::HashMap;
use std::fs::{self, File};
use std::hash::{DefaultHasher, Hash, Hasher};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock, PoisonError};
use ward_analysis_api::infrastructure::zip::ZipReader;

const CLASS: &str = ".class";
/// How deep the folders of a class directory are read for its digest, which ends a cycle of links.
const MAX_DEPTH: usize = 64;

/// The class file path of a binary name such as `java.util.Map$Entry`.
fn resource(binary: &str) -> String {
    format!("{}{CLASS}", binary.replace('.', "/"))
}

/// One classpath entry: a jar, or a directory of class files.
enum Entry {
    Jar { archive: Mutex<ZipReader<File>>, names: HashMap<String, usize> },
    Directory(PathBuf),
}

impl Entry {
    fn open(path: &Path) -> Option<Entry> {
        if path.is_dir() {
            return Some(Entry::Directory(path.to_path_buf()));
        }
        let archive = ZipReader::new(File::open(path).ok()?).ok()?;
        let names = archive.names().enumerate().map(|(index, name)| (name.to_owned(), index)).collect();
        Some(Entry::Jar { archive: Mutex::new(archive), names })
    }

    fn holds(&self, resource: &str) -> bool {
        match self {
            Entry::Jar { names, .. } => names.contains_key(resource),
            Entry::Directory(root) => root.join(resource).is_file(),
        }
    }

    /// Hashes what the entry holds: the checksums of a jar, the class files of a directory.
    fn hash_into(&self, hasher: &mut DefaultHasher) {
        match self {
            Entry::Directory(root) => hash_classes(root, MAX_DEPTH, hasher),
            Entry::Jar { archive, .. } => {
                archive.lock().unwrap_or_else(PoisonError::into_inner).checksums().for_each(|entry| entry.hash(hasher));
            }
        }
    }

    fn bytes(&self, resource: &str) -> Option<Vec<u8>> {
        match self {
            Entry::Directory(root) => fs::read(root.join(resource)).ok(),
            Entry::Jar { archive, names } => {
                let index = *names.get(resource)?;
                archive.lock().unwrap_or_else(PoisonError::into_inner).contents(index).ok()
            }
        }
    }
}

/// Hashes the name and the bytes of each class file under `folder`, in name order.
fn hash_classes(folder: &Path, depth: usize, hasher: &mut DefaultHasher) {
    let Ok(listed) = fs::read_dir(folder) else { return };
    let mut paths: Vec<PathBuf> = listed.filter_map(|entry| entry.ok().map(|entry| entry.path())).collect();
    paths.sort();
    for path in paths {
        if path.is_dir() {
            if let Some(deeper) = depth.checked_sub(1) {
                path.file_name().hash(hasher);
                hash_classes(&path, deeper, hasher);
            }
        } else if path.to_string_lossy().ends_with(CLASS) {
            path.file_name().hash(hasher);
            fs::read(&path).ok().hash(hasher);
        }
    }
}

/// The classes of `base` (the JDK) first, then those of each classpath entry in order.
pub struct ClasspathLibrary {
    base: Arc<dyn JvmLibrary>,
    entries: Vec<Entry>,
    digest: OnceLock<u64>,
}

impl ClasspathLibrary {
    /// The library of `entries` over `base`; an entry that is not a readable jar or directory is left out.
    #[must_use]
    pub fn new(base: Arc<dyn JvmLibrary>, entries: &[PathBuf]) -> Self {
        let entries = entries.iter().filter_map(|path| Entry::open(path)).collect();
        Self { base, entries, digest: OnceLock::new() }
    }
}

impl JvmLibrary for ClasspathLibrary {
    fn class_bytes(&self, binary: &str) -> Option<Vec<u8>> {
        if let Some(bytes) = self.base.class_bytes(binary) {
            return Some(bytes);
        }
        let resource = resource(binary);
        self.entries.iter().find_map(|entry| entry.bytes(&resource))
    }

    fn code_bytes(&self, binary: &str) -> Option<Vec<u8>> {
        if let Some(bytes) = self.base.code_bytes(binary) {
            return Some(bytes);
        }
        let resource = resource(binary);
        self.entries.iter().find_map(|entry| entry.bytes(&resource))
    }

    fn exists(&self, binary: &str) -> bool {
        self.base.exists(binary) || {
            let resource = resource(binary);
            self.entries.iter().any(|entry| entry.holds(&resource))
        }
    }

    fn digest(&self) -> u64 {
        *self.digest.get_or_init(|| {
            let mut hasher = DefaultHasher::new();
            self.base.digest().hash(&mut hasher);
            self.entries.iter().for_each(|entry| entry.hash_into(&mut hasher));
            hasher.finish()
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ward_analysis_api::infrastructure::zip::stored_archive;

    struct Base;

    impl JvmLibrary for Base {
        fn class_bytes(&self, binary: &str) -> Option<Vec<u8>> {
            (binary == "java.lang.Object").then(|| b"jdk".to_vec())
        }

        fn exists(&self, binary: &str) -> bool {
            binary == "java.lang.Object"
        }
    }

    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("ward-classpath-{name}-{}", std::process::id()));
        fs::create_dir_all(&dir).expect("dir");
        dir
    }

    fn jar(dir: &Path) -> PathBuf {
        let path = dir.join("lib.jar");
        fs::write(&path, stored_archive(&[("org/acme/Util$Inner.class", b"jar")])).expect("jar");
        path
    }

    #[test]
    fn jars_and_directories_hold_classes_behind_the_jdk() {
        let dir = scratch("entries");
        fs::create_dir_all(dir.join("classes/org/acme")).expect("tree");
        fs::write(dir.join("classes/org/acme/Dir.class"), b"dir").expect("class");
        let library = ClasspathLibrary::new(Arc::new(Base), &[jar(&dir), dir.join("classes"), dir.join("missing.jar")]);
        assert_eq!(library.class_bytes("java.lang.Object"), Some(b"jdk".to_vec()));
        assert_eq!(library.class_bytes("org.acme.Util$Inner"), Some(b"jar".to_vec()));
        assert_eq!(library.class_bytes("org.acme.Dir"), Some(b"dir".to_vec()));
        assert!(library.exists("org.acme.Dir") && library.exists("org.acme.Util$Inner"));
        assert!(!library.exists("org.acme.Gone") && library.class_bytes("org.acme.Gone").is_none());
        fs::remove_dir_all(dir).expect("the scratch folder is removed");
    }
}
