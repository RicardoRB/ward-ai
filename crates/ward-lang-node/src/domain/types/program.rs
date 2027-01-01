//! The declarations a unit can see, as 0.12.x `Program`, `Module`, `Globals`, `Namespace`, `Sym`,
//! `NameRef`, `Names` and `ModuleSyms` resolve them: the files of the project, of its packages and
//! of the TypeScript library, read on demand.

use super::codec;
use super::files::{DeclarationCache, DeclarationFiles};
use super::locator::{bare, directory_of, installed, normalize, package_directory, path_target, relative, string_field, types_name};
use super::model::{Decl, DeclKind, Export, FileDecls, Header, TsType};
use super::read::{self, GLOBAL};
use std::collections::{BTreeSet, HashMap, HashSet, VecDeque};
use std::fmt;
use std::sync::{Arc, Mutex, OnceLock, PoisonError, Weak};
use std::thread::{self, ThreadId};
use ward_analysis_api::domain::ir::{AnalysisLanguage, SourceUnit};
use ward_analysis_api::domain::port::LanguageFrontend;

const TYPESCRIPT_LIB: &str = "node_modules/typescript/lib/";
const TYPES_ROOT: &str = "node_modules/@types";
const LIB_ENTRIES: [&str; 2] = ["lib.esnext.full.d.ts", "lib.d.ts"];
const DEFAULT: &str = "default";
const STAR: &str = "*";
const ASSIGNMENT: &str = "=";

/// Resolves a specifier from a file to a file of the project.
pub type ProjectResolver = Box<dyn Fn(&str, &str) -> Option<String> + Send + Sync>;

fn locked<T>(mutex: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Where a name is looked up.
#[derive(Clone)]
pub enum Lookup {
    Module(Arc<Module>),
    Namespace(Arc<Namespace>),
    Globals(Weak<Program>),
}

impl Lookup {
    /// The declarations `name` has in scope here.
    pub fn find(&self, name: &str) -> Option<Sym> {
        match self {
            Self::Module(module) => module.find(name),
            Self::Namespace(namespace) => namespace.find(name),
            Self::Globals(program) => program.upgrade().and_then(|program| program.globals.find(name)),
        }
    }

    /// The declarations exported here as `name`.
    pub fn exported(&self, name: &str) -> Option<Sym> {
        match self {
            Self::Module(module) => module.exported(name),
            Self::Namespace(namespace) => namespace.exported(name),
            Self::Globals(program) => program.upgrade().and_then(|program| program.globals.find(name)),
        }
    }

    /// Whether names resolve here as in `other`: the same module, or the same namespace in one.
    pub fn is(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Module(one), Self::Module(two)) => Arc::ptr_eq(one, two),
            (Self::Namespace(one), Self::Namespace(two)) => Arc::ptr_eq(&one.decl, &two.decl) && one.parent.is(&two.parent),
            (Self::Globals(one), Self::Globals(two)) => Weak::ptr_eq(one, two),
            _ => false,
        }
    }
}

/// One declaration and the scope its names resolve in.
#[derive(Clone)]
pub struct Located {
    pub decl: Arc<Decl>,
    pub scope: Lookup,
}

/// The declarations a name resolves to.
#[derive(Clone)]
pub struct Sym {
    pub parts: Vec<Located>,
}

impl Sym {
    /// The declarations that declare a type.
    pub fn types(&self) -> Vec<&Located> {
        self.parts.iter().filter(|located| located.decl.is_type()).collect()
    }

    /// The declarations of `kind`.
    pub fn of(&self, kind: DeclKind) -> Vec<&Located> {
        self.parts.iter().filter(|located| located.decl.kind == kind).collect()
    }

    /// These declarations, then those of `other`.
    #[must_use]
    pub fn join(mut self, other: Option<Self>) -> Self {
        if let Some(other) = other {
            self.parts.extend(other.parts);
        }
        self
    }

    /// The declarations `decls` in `scope`, none when there are none.
    pub fn of_decls(decls: &[Arc<Decl>], scope: &Lookup) -> Option<Self> {
        (!decls.is_empty()).then(|| Self { parts: decls.iter().map(|decl| Located { decl: Arc::clone(decl), scope: scope.clone() }).collect() })
    }
}

/// `first`, then `second`.
pub fn join(first: Option<Sym>, second: Option<Sym>) -> Option<Sym> {
    match first {
        None => second,
        Some(first) => Some(first.join(second)),
    }
}

/// A name and where it resolves, resolved once when first asked.
pub struct NameRef {
    scope: Option<Lookup>,
    name: String,
    resolved: OnceLock<Option<Sym>>,
}

impl NameRef {
    /// `name` as `scope` resolves it.
    pub fn new(scope: Lookup, name: impl Into<String>) -> Self {
        Self { scope: Some(scope), name: name.into(), resolved: OnceLock::new() }
    }

    /// `name`, already resolved to `sym`.
    pub fn resolved(sym: Option<Sym>, name: impl Into<String>) -> Self {
        Self { scope: None, name: name.into(), resolved: OnceLock::from(sym) }
    }

    /// The declarations of the name.
    pub fn sym(&self) -> Option<Sym> {
        self.resolved.get_or_init(|| self.scope.as_ref().and_then(|scope| resolve(scope, &self.name))).clone()
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    /// Whether the name is declared: it resolves, or it is a dotted name (an enum member, a member
    /// of a namespace) whose first part does.
    pub fn is_declared(&self) -> bool {
        self.sym().is_some() || self.name.split_once('.').is_some_and(|(head, _)| self.scope.as_ref().is_some_and(|scope| scope.find(head).is_some()))
    }
}

impl PartialEq for NameRef {
    fn eq(&self, other: &Self) -> bool {
        std::ptr::eq(self, other)
    }
}

impl fmt::Debug for NameRef {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "NameRef({})", self.name)
    }
}

/// The declarations of a dotted `name` in `scope`.
pub fn resolve(scope: &Lookup, name: &str) -> Option<Sym> {
    let mut segments = name.split('.');
    let mut current = scope.find(segments.next()?)?;
    for part in segments {
        current = member(&current, part)?;
    }
    Some(current)
}

/// What the namespaces of `sym` export as `name`, the later ones first.
pub fn member(sym: &Sym, name: &str) -> Option<Sym> {
    sym.parts
        .iter()
        .filter(|located| located.decl.kind == DeclKind::Namespace)
        .filter_map(|located| exported_by(located, name))
        .reduce(|first, second| second.join(Some(first)))
}

fn exported_by(located: &Located, name: &str) -> Option<Sym> {
    if let (true, Lookup::Module(module)) = (located.decl.has(Decl::MODULE), &located.scope) {
        return module.exported(name);
    }
    Namespace::new(Arc::clone(&located.decl), located.scope.clone()).exported(name)
}

/// The scope of a namespace's body.
pub struct Namespace {
    decl: Arc<Decl>,
    parent: Lookup,
}

impl Namespace {
    /// The namespace `decl`, inside `parent`.
    pub fn new(decl: Arc<Decl>, parent: Lookup) -> Arc<Self> {
        Arc::new(Self { decl, parent })
    }

    fn find(self: &Arc<Self>, name: &str) -> Option<Sym> {
        if let Some(own) = self.exported(name) {
            return Some(own);
        }
        let local: Vec<Arc<Decl>> = self.decl.body.iter().filter(|decl| decl.name == name).cloned().collect();
        Sym::of_decls(&local, &Lookup::Namespace(Arc::clone(self))).or_else(|| self.parent.find(name))
    }

    fn exported(self: &Arc<Self>, name: &str) -> Option<Sym> {
        let implicit = self.decl.body.iter().all(|decl| !decl.has(Decl::EXPORTED));
        let found: Vec<Arc<Decl>> = self.decl.body.iter().filter(|decl| decl.name == name && (implicit || decl.has(Decl::EXPORTED))).cloned().collect();
        Sym::of_decls(&found, &Lookup::Namespace(Arc::clone(self)))
    }
}

/// What a module is.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ModuleKind {
    File,
    Ambient,
    Global,
}

/// The declarations of a file, an ambient module or the global scope of a script.
pub struct Module {
    program: Weak<Program>,
    path: String,
    file: Arc<FileDecls>,
    decls: Vec<Arc<Decl>>,
    kind: ModuleKind,
    declared: HashMap<String, Vec<Arc<Decl>>>,
    /// The names being resolved, by thread: a name that comes back in the query of the same thread is a
    /// cycle, and one that another thread resolves is not.
    resolving: Mutex<HashSet<(ThreadId, String)>>,
}

impl Module {
    fn new(program: Weak<Program>, path: impl Into<String>, file: Arc<FileDecls>, decls: Vec<Arc<Decl>>, kind: ModuleKind) -> Arc<Self> {
        let mut declared: HashMap<String, Vec<Arc<Decl>>> = HashMap::new();
        for decl in &decls {
            declared.entry(decl.name.clone()).or_default().push(Arc::clone(decl));
        }
        Arc::new(Self { program, path: path.into(), file, decls, kind, declared, resolving: Mutex::new(HashSet::new()) })
    }

    pub fn decls(&self) -> &[Arc<Decl>] {
        &self.decls
    }

    fn lookup(self: &Arc<Self>) -> Lookup {
        Lookup::Module(Arc::clone(self))
    }

    fn globals_find(&self, name: &str) -> Option<Sym> {
        self.program.upgrade().and_then(|program| program.globals.find(name))
    }

    /// The declarations `name` has in scope in the module: its own and imported ones, then the
    /// global ones.
    pub fn find(self: &Arc<Self>, name: &str) -> Option<Sym> {
        if self.kind == ModuleKind::Global {
            return self.globals_find(name);
        }
        let imported = self.imported(name);
        let local = match self.own(name) {
            None => imported,
            Some(own) => Some(own.join(imported)),
        };
        local.or_else(|| self.globals_find(name))
    }

    /// The declarations the module itself declares as `name`.
    pub fn own(self: &Arc<Self>, name: &str) -> Option<Sym> {
        self.declared.get(name).and_then(|decls| Sym::of_decls(decls, &self.lookup()))
    }

    /// Whether the module declares or imports `name`, which then is not the global one.
    pub fn binds(&self, name: &str) -> bool {
        self.declared.contains_key(name) || self.file.imports.contains_key(name)
    }

    fn names(&self) -> Vec<String> {
        self.declared.keys().cloned().collect()
    }
}

/// Entering scopes and reading imports and exports.
impl Module {
    fn enter(&self, key: &str) -> bool {
        locked(&self.resolving).insert((thread::current().id(), key.to_owned()))
    }

    fn leave(&self, key: &str) {
        locked(&self.resolving).remove(&(thread::current().id(), key.to_owned()));
    }

    fn imported(self: &Arc<Self>, name: &str) -> Option<Sym> {
        let origin = self.file.imports.get(name)?;
        if !self.enter(name) {
            return None;
        }
        let found = self.program.upgrade().and_then(|program| program.module_for(&self.path, &origin.specifier)).and_then(|target| {
            if origin.member == STAR {
                Some(Sym { parts: vec![Located { decl: Arc::new(namespace_of(&origin.specifier, &target)), scope: target.lookup() }] })
            } else {
                target.exported(&origin.member)
            }
        });
        self.leave(name);
        found
    }

    /// The declarations the module exports as `name`.
    pub fn exported(self: &Arc<Self>, name: &str) -> Option<Sym> {
        let key = format!("export:{name}");
        if !self.enter(&key) {
            return None;
        }
        let mut found = self.explicit(name);
        for export in &self.file.exports {
            found = join(found, self.from_clause(export, name));
        }
        self.leave(&key);
        found
    }

    fn explicit(self: &Arc<Self>, name: &str) -> Option<Sym> {
        let implicit = (self.kind != ModuleKind::File || self.path.ends_with(".d.ts")) && self.file.exports.is_empty() && self.decls.iter().all(|decl| !decl.has(Decl::EXPORTED));
        let found: Vec<Arc<Decl>> = self
            .decls
            .iter()
            .filter(|decl| (decl.name == name || (decl.has(Decl::DEFAULT) && name == DEFAULT)) && (implicit || decl.has(Decl::EXPORTED)))
            .cloned()
            .collect();
        Sym::of_decls(&found, &self.lookup())
    }

    fn from_clause(self: &Arc<Self>, export: &Export, name: &str) -> Option<Sym> {
        if export.exported == ASSIGNMENT {
            let target = self.find(&export.local)?;
            return if name == DEFAULT { Some(target) } else { member(&target, name) };
        }
        if export.specifier.is_empty() {
            return if export.exported == name { self.find(&export.local) } else { None };
        }
        let target = self.program.upgrade()?.module_for(&self.path, &export.specifier)?;
        if export.local == STAR {
            if export.exported == name {
                return Some(Sym { parts: vec![Located { decl: Arc::new(namespace_of(&export.specifier, &target)), scope: target.lookup() }] });
            }
            return (export.exported == STAR && name != DEFAULT).then(|| target.exported(name)).flatten();
        }
        if export.exported == name { target.exported(&export.local) } else { None }
    }
}

fn namespace_of(specifier: &str, target: &Module) -> Decl {
    Decl { kind: DeclKind::Namespace, name: specifier.to_owned(), header: Header::default(), members: Vec::new(), ty: TsType::Unknown, body: target.decls.clone(), flags: Decl::MODULE }
}

struct GlobalIndex {
    symbols: HashMap<String, Sym>,
    ambient: HashMap<String, Vec<Arc<Decl>>>,
}

impl GlobalIndex {
    /// The declarations of the ambient module `specifier`. `x` and `node:x` are one module when both
    /// are declared or `x` alone is: the declarations of Node write it under one name and export it
    /// again under the other, and an ambient module keeps no export clause, so both are read.
    /// `x` is not `node:x` when nothing declares `x`: a package may have that name.
    fn built_in_or_declared(&self, specifier: &str) -> Option<Vec<Arc<Decl>>> {
        let plain = bare(specifier);
        let prefixed = format!("node:{plain}");
        let written = self.ambient.get(specifier);
        if written.is_none() && plain == specifier {
            return None;
        }
        let found: Vec<Arc<Decl>> = [plain, prefixed.as_str()].iter().filter_map(|name| self.ambient.get(*name)).flatten().cloned().collect();
        (written.is_some() || !found.is_empty()).then_some(found)
    }
}

/// The global declarations: the TypeScript library, the project's own `.d.ts` files outside
/// `node_modules`, the `@types` packages and the files they reference.
pub struct Globals {
    program: Weak<Program>,
    project_declaration_files: BTreeSet<String>,
    index: OnceLock<GlobalIndex>,
    ambient_modules: Mutex<HashMap<String, Arc<Module>>>,
}

impl Globals {
    fn find(&self, name: &str) -> Option<Sym> {
        self.index().symbols.get(name).cloned()
    }

    fn ambient_module(&self, specifier: &str) -> Option<Arc<Module>> {
        let decls = self.index().built_in_or_declared(specifier)?;
        let mut modules = locked(&self.ambient_modules);
        Some(Arc::clone(modules.entry(specifier.to_owned()).or_insert_with(|| Module::new(self.program.clone(), format!("module:{specifier}"), Arc::new(FileDecls::default()), decls, ModuleKind::Ambient))))
    }

    fn index(&self) -> &GlobalIndex {
        self.index.get_or_init(|| {
            let mut index = GlobalIndex { symbols: HashMap::new(), ambient: HashMap::new() };
            if let Some(program) = self.program.upgrade() {
                for module in self.modules(&program, &mut index.ambient) {
                    for name in module.names() {
                        let own = module.own(&name);
                        let merged = match index.symbols.remove(&name) {
                            None => own,
                            Some(known) => Some(known.join(own)),
                        };
                        if let Some(merged) = merged {
                            index.symbols.insert(name, merged);
                        }
                    }
                }
            }
            index
        })
    }

    fn modules(&self, program: &Arc<Program>, ambient: &mut HashMap<String, Vec<Arc<Decl>>>) -> Vec<Arc<Module>> {
        let mut modules = Vec::new();
        let mut seen = HashSet::new();
        let mut queue: VecDeque<String> = library_entries(program.files.as_ref()).into_iter().collect();
        queue.extend(self.project_declaration_files.iter().cloned());
        queue.extend(types_entries(program.files.as_ref()));
        while let Some(path) = queue.pop_front() {
            if seen.insert(path.clone()) {
                let file = program.file(&path);
                if !file.is_module {
                    modules.push(Module::new(Arc::downgrade(program), path.clone(), Arc::clone(&file), file.decls.clone(), ModuleKind::Global));
                }
                if let Some(augmentation) = file.modules.get(GLOBAL) {
                    modules.push(Module::new(Arc::downgrade(program), format!("{path}#global"), Arc::clone(&file), augmentation.clone(), ModuleKind::Global));
                }
                for (specifier, decls) in &file.modules {
                    if specifier != GLOBAL {
                        ambient.entry(specifier.clone()).or_default().extend(decls.iter().cloned());
                    }
                }
                queue.extend(file.references.iter().filter_map(|reference| reference_target(program.files.as_ref(), &path, reference)));
            }
        }
        modules
    }
}

fn reference_target(files: &dyn DeclarationFiles, from: &str, reference: &str) -> Option<String> {
    let (kind, value) = reference.split_once(':')?;
    let candidate = match kind {
        "lib" => format!("{TYPESCRIPT_LIB}lib.{value}.d.ts"),
        "path" => path_target(from, value),
        _ => types_entry(files, &format!("{TYPES_ROOT}/{}", types_name(value))),
    };
    files.exists(&candidate).then_some(candidate)
}

fn library_entries(files: &dyn DeclarationFiles) -> Vec<String> {
    LIB_ENTRIES.iter().map(|entry| format!("{TYPESCRIPT_LIB}{entry}")).find(|entry| files.exists(entry)).into_iter().collect()
}

fn types_entries(files: &dyn DeclarationFiles) -> Vec<String> {
    let mut names = files.list(TYPES_ROOT);
    names.sort();
    names.into_iter().map(|name| types_entry(files, &format!("{TYPES_ROOT}/{name}"))).filter(|entry| files.exists(entry)).collect()
}

fn types_entry(files: &dyn DeclarationFiles, directory: &str) -> String {
    let manifest = files.read(&format!("{directory}/package.json")).unwrap_or_default();
    let field = string_field(&manifest, &["types", "typings"]).unwrap_or_else(|| "index.d.ts".to_owned());
    normalize(&format!("{directory}/{field}"))
}

/// The declarations a project's units can see, read once per file.
pub struct Program {
    files: Arc<dyn DeclarationFiles>,
    cache: Arc<dyn DeclarationCache>,
    frontend: Arc<dyn LanguageFrontend>,
    project_resolver: ProjectResolver,
    globals: Globals,
    parsed: Mutex<HashMap<String, Arc<FileDecls>>>,
    modules: Mutex<HashMap<String, Arc<Module>>>,
    /// The file each specifier names from a directory: a name is looked up through the same
    /// imports and re-exports many times, and a package asks the disk for every `node_modules`.
    located: Mutex<HashMap<(String, String), Option<String>>>,
}

impl Program {
    /// The program over `files`, parsing them with `frontend` and keeping the declarations of package
    /// files in `cache`; `project_files` are the source files of the project and `project_resolver`
    /// resolves a specifier to one of them.
    pub fn new(files: Arc<dyn DeclarationFiles>, cache: Arc<dyn DeclarationCache>, frontend: Arc<dyn LanguageFrontend>, project_files: &BTreeSet<String>, project_resolver: ProjectResolver) -> Arc<Self> {
        let declarations: BTreeSet<String> = project_files.iter().filter(|path| path.ends_with(".d.ts") && !path.contains("node_modules/")).cloned().collect();
        Arc::new_cyclic(|program| Self {
            files,
            cache,
            frontend,
            project_resolver,
            globals: Globals { program: program.clone(), project_declaration_files: declarations, index: OnceLock::new(), ambient_modules: Mutex::new(HashMap::new()) },
            parsed: Mutex::new(HashMap::new()),
            modules: Mutex::new(HashMap::new()),
            located: Mutex::new(HashMap::new()),
        })
    }

    /// What the file at `path` declares, empty when it cannot be read.
    pub fn file(&self, path: &str) -> Arc<FileDecls> {
        if let Some(known) = locked(&self.parsed).get(path) {
            return Arc::clone(known);
        }
        let loaded = Arc::new(self.load(path));
        Arc::clone(locked(&self.parsed).entry(path.to_owned()).or_insert(loaded))
    }

    /// The declarations of a package file from the cache when its package is unchanged, otherwise
    /// parsed and stored.
    fn load(&self, path: &str) -> FileDecls {
        let key = package_directory(path).and_then(|directory| self.files.package_hash(&directory)).map(|hash| format!("{hash}:{path}"));
        if let Some(cached) = key.as_deref().and_then(|key| self.cache.load(key)).and_then(|bytes| codec::decode(&bytes)) {
            return cached;
        }
        let Some(text) = self.files.read(path) else {
            return FileDecls::default();
        };
        let decls = self.parse(path, &text);
        if let Some((key, bytes)) = key.zip(codec::encode(&decls)) {
            self.cache.store(&key, &bytes);
        }
        decls
    }

    fn parse(&self, path: &str, text: &str) -> FileDecls {
        let language = if is_javascript(path) { AnalysisLanguage::JavaScript } else { AnalysisLanguage::TypeScript };
        SourceUnit::new(path, language, text).map(|unit| read::read(&self.frontend.parse(&unit).tree, text)).unwrap_or_default()
    }

    fn file_module(self: &Arc<Self>, path: &str) -> Arc<Module> {
        if let Some(known) = locked(&self.modules).get(path) {
            return Arc::clone(known);
        }
        let decls = self.file(path);
        let module = Module::new(Arc::downgrade(self), path, Arc::clone(&decls), decls.decls.clone(), ModuleKind::File);
        Arc::clone(locked(&self.modules).entry(path.to_owned()).or_insert(module))
    }

    /// The module of the unit at `path`, which declares `decls`.
    pub fn unit_module(self: &Arc<Self>, path: &str, decls: FileDecls) -> Arc<Module> {
        let decls = Arc::new(decls);
        Module::new(Arc::downgrade(self), path, Arc::clone(&decls), decls.decls.clone(), ModuleKind::File)
    }

    /// The module that `specifier` names from `from`.
    pub fn module_for(self: &Arc<Self>, from: &str, specifier: &str) -> Option<Arc<Module>> {
        match self.locate(from, specifier) {
            Some(path) => Some(self.file_module(&path)),
            None if specifier.starts_with('.') => None,
            None => self.globals.ambient_module(specifier),
        }
    }

    /// The file that `specifier` names from `from`, which depends only on the directory of `from`.
    fn locate(&self, from: &str, specifier: &str) -> Option<String> {
        let key = (directory_of(from).to_owned(), specifier.to_owned());
        if let Some(known) = locked(&self.located).get(&key) {
            return known.clone();
        }
        let files = self.files.as_ref();
        let found = (self.project_resolver)(from, specifier)
            .or_else(|| if specifier.starts_with('.') { relative(files, from, specifier) } else { installed(files, from, specifier) });
        locked(&self.located).insert(key, found.clone());
        found
    }

    /// The global declarations of `name`.
    pub fn global(&self, name: &str) -> Option<Sym> {
        self.globals.find(name)
    }

    /// The global scope.
    pub fn global_scope(self: &Arc<Self>) -> Lookup {
        Lookup::Globals(Arc::downgrade(self))
    }
}

pub(crate) fn is_javascript(path: &str) -> bool {
    let Some((_, extension)) = path.rsplit_once('.') else {
        return false;
    };
    matches!(extension.strip_prefix(['c', 'm']).unwrap_or(extension), "js" | "jsx")
}
