//! The classes a unit can see: those of the library (read from class files on demand), those of
//! the project sources, and those the unit being typed declares itself.
use super::classfile;
use super::model::JvmClass;
use std::collections::HashMap;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::sync::{Arc, Mutex, PoisonError};

/// Where the compiled classes of a JDK or a library are read from.
pub trait JvmLibrary: Send + Sync {
    /// The bytes of the class file of a binary name such as `java.util.Map$Entry`.
    fn class_bytes(&self, binary: &str) -> Option<Vec<u8>>;

    /// Whether the library holds a class of this binary name.
    fn exists(&self, binary: &str) -> bool;
}

type Cache = Mutex<HashMap<String, Option<Arc<JvmClass>>>>;

/// The classes by binary name.
#[derive(Clone)]
pub(super) struct Classes {
    library: Arc<dyn JvmLibrary>,
    project: Arc<HashMap<String, Arc<JvmClass>>>,
    cache: Arc<Cache>,
    local: Arc<HashMap<String, Arc<JvmClass>>>,
}

impl Classes {
    pub(super) fn new(library: Arc<dyn JvmLibrary>, project: HashMap<String, Arc<JvmClass>>) -> Self {
        Self {
            library,
            project: Arc::new(project),
            cache: Arc::new(Mutex::new(HashMap::new())),
            local: Arc::new(HashMap::new()),
        }
    }

    /// The same classes with those a unit declares added, which win over any other.
    pub(super) fn with_local(&self, local: HashMap<String, Arc<JvmClass>>) -> Self {
        Self { local: Arc::new(local), ..self.clone() }
    }

    pub(super) fn find(&self, name: &str) -> Option<Arc<JvmClass>> {
        if let Some(found) = self.local.get(name).or_else(|| self.project.get(name)) {
            return Some(Arc::clone(found));
        }
        let mut cache = self.cache.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(known) = cache.get(name) {
            return known.clone();
        }
        let read = self.library.class_bytes(name).and_then(|bytes| classfile::read(&bytes)).map(Arc::new);
        cache.insert(name.to_owned(), read.clone());
        read
    }

    pub(super) fn exists(&self, name: &str) -> bool {
        self.local.contains_key(name) || self.project.contains_key(name) || self.library.exists(name)
    }

    /// The digest of the project classes as the files that use them read them: names, kinds,
    /// supertypes, members with their types, constants and annotations. A file's cached facts
    /// depend on it, and an edit of a method body leaves it as it was.
    pub(super) fn project_digest(&self) -> String {
        let mut names: Vec<&String> = self.project.keys().collect();
        names.sort();
        let mut hasher = DefaultHasher::new();
        for name in names {
            (name, format!("{:?}", self.project[name])).hash(&mut hasher);
        }
        format!("{:x}", hasher.finish())
    }
}
