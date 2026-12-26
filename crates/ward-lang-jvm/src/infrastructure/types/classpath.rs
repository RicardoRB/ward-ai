//! The library classes of a project's classpath: the class files of its jars and directories,
//! behind the JDK image, as one [`JvmLibrary`]. An entry that cannot be read holds no class.
use crate::domain::types::JvmLibrary;
use std::collections::HashMap;
use std::fs::{self, File};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};
use ward_analysis_api::infrastructure::zip::ZipReader;

const CLASS: &str = ".class";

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

/// The classes of `base` (the JDK) first, then those of each classpath entry in order.
pub struct ClasspathLibrary {
    base: Arc<dyn JvmLibrary>,
    entries: Vec<Entry>,
}

impl ClasspathLibrary {
    /// The library of `entries` over `base`; an entry that is not a readable jar or directory is left out.
    #[must_use]
    pub fn new(base: Arc<dyn JvmLibrary>, entries: &[PathBuf]) -> Self {
        let entries = entries.iter().filter_map(|path| Entry::open(path)).collect();
        Self { base, entries }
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
