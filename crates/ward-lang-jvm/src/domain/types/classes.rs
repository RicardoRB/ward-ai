//! The classes a unit can see: those of the library (read from class files on demand), those of
//! the project sources, and those the unit being typed declares itself.
use super::classfile;
use super::model::{JvmClass, JvmMethod, RawEquals};
#[cfg(test)]
use std::collections::BTreeMap;
use std::collections::{BTreeSet, HashMap};
use std::sync::{Arc, Mutex, OnceLock, PoisonError};

/// Where the compiled classes of a JDK or a library are read from.
pub trait JvmLibrary: Send + Sync {
    /// The bytes of the class file of a binary name such as `java.util.Map$Entry`.
    fn class_bytes(&self, binary: &str) -> Option<Vec<u8>>;

    /// The bytes of the class file with the code of its methods, for a library whose
    /// [`JvmLibrary::class_bytes`] may give signatures only.
    fn code_bytes(&self, binary: &str) -> Option<Vec<u8>> {
        self.class_bytes(binary)
    }

    /// Whether the library holds a class of this binary name.
    fn exists(&self, binary: &str) -> bool;

    /// A digest of what the classes are read from, which the cached result of a file typed against
    /// them depends on; the same for a library that cannot change.
    fn digest(&self) -> u64 {
        0
    }
}

type Cache = Mutex<HashMap<String, Option<Arc<JvmClass>>>>;

/// The classes by binary name.
#[derive(Clone)]
pub(super) struct Classes {
    library: Arc<dyn JvmLibrary>,
    project: Arc<HashMap<String, Arc<JvmClass>>>,
    cache: Arc<Cache>,
    /// What the `equals(Object)` of the library classes read for their code does.
    code: Arc<Mutex<HashMap<String, Option<RawEquals>>>>,
    local: Arc<HashMap<String, Arc<JvmClass>>>,
    /// The digest of the project classes.
    digest: Arc<str>,
    /// The interfaces that a concrete project class implements together, built on first use.
    co_implemented: Arc<OnceLock<HashMap<String, BTreeSet<String>>>>,
}

impl Classes {
    pub(super) fn new(library: Arc<dyn JvmLibrary>, project: HashMap<String, Arc<JvmClass>>, digest: String) -> Self {
        Self {
            digest: digest.into(),
            library,
            project: Arc::new(project),
            cache: Arc::new(Mutex::new(HashMap::new())),
            code: Arc::new(Mutex::new(HashMap::new())),
            local: Arc::new(HashMap::new()),
            co_implemented: Arc::new(OnceLock::new()),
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

    /// The other interfaces that a concrete class of the project implements beside `interface`.
    /// `interfaces_of` gives the interfaces above a class.
    pub(super) fn co_implemented(&self, interface: &str, interfaces_of: impl Fn(&JvmClass) -> Vec<String>) -> Vec<String> {
        let together = self.co_implemented.get_or_init(|| {
            let mut together: HashMap<String, BTreeSet<String>> = HashMap::new();
            for class in self.project.values().filter(|class| class.is_concrete()) {
                let interfaces = interfaces_of(class);
                for one in interfaces.iter().filter(|_| interfaces.len() > 1) {
                    together.entry(one.clone()).or_default().extend(interfaces.iter().cloned());
                }
            }
            together
        });
        together.get(interface).map_or_else(Vec::new, |others| others.iter().filter(|name| *name != interface).cloned().collect())
    }

    /// What the `equals(Object)` of a library class does, read from the class file with its code;
    /// for a class whose [`Classes::find`] gives no code.
    pub(super) fn equals_code(&self, name: &str) -> Option<RawEquals> {
        if self.local.contains_key(name) || self.project.contains_key(name) {
            return None;
        }
        let mut cache = self.code.lock().unwrap_or_else(PoisonError::into_inner);
        cache.entry(name.to_owned()).or_insert_with(|| self.read_equals_code(name)).clone()
    }

    fn read_equals_code(&self, name: &str) -> Option<RawEquals> {
        let class = classfile::read(&self.library.code_bytes(name)?)?;
        class.methods.into_iter().find(JvmMethod::is_object_equals)?.equals
    }

    /// Whether the project's sources or the unit itself declare the class, which a library class
    /// of the same name does not.
    pub(super) fn declares(&self, name: &str) -> bool {
        self.local.contains_key(name) || self.project.contains_key(name)
    }

    pub(super) fn exists(&self, name: &str) -> bool {
        self.local.contains_key(name) || self.project.contains_key(name) || self.library.exists(name)
    }

    /// The digest of the project classes as the files that use them read them: names, kinds,
    /// supertypes, members with their types, constants and annotations; and of what the library
    /// is read from (the JDK, its release and the classpath). A file's cached facts depend on it,
    /// and an edit of a method body leaves it as it was.
    pub(super) fn project_digest(&self) -> String {
        self.digest.to_string()
    }

    /// The project classes as text, by name.
    #[cfg(test)]
    pub(super) fn project_models(&self) -> BTreeMap<String, String> {
        self.project.iter().map(|(name, class)| (name.clone(), format!("{class:?}"))).collect()
    }
}
