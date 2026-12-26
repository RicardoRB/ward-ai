//! The callers of a flag parameter (`flag-parameter-only-selects-branch`) that a name alone does
//! not settle. A call counts when its receiver is known to be the declaring type:
//! - `T.M(..)` for a static method, also written with its namespace, or `M(..)` under
//!   `using static`;
//! - `x.M(..)`, `x?.M(..)` and `this.x.M(..)` where every declaration of `x` in the calling member,
//!   else in its type, says `T` (or `var x = new T(..)`);
//! - `new T(..).M(..)`, and `M(..)` inside another part of `T`;
//! - for a constructor, `new T(..)`, `T x = new(..)`, `: this(..)` and `: base(..)`.
//!
//! `T` must be the one type its name means where the call is, and no other overload of it may take
//! the call. Anything else reports nothing.
//!
//! The check reads a [`Summary`] of each file, which the engine keeps in the cache, and joins them.

mod summary;
mod text;

use super::smells::{reaches, takes};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use summary::{Call, Flag, Method, Summary, Target, Type, join};
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::{FileSummaries, ProjectCheck};
use ward_analysis_engine::domain::rule::ProjectMatch;

/// The flag parameters of the project: those a call of their own file or of another file flags.
pub struct FlagParameterCheck {
    message: String,
}

impl FlagParameterCheck {
    #[must_use]
    pub const fn new(message: String) -> Self {
        Self { message }
    }

    fn report(&self, files: &BTreeMap<&str, Summary>) -> Vec<ProjectMatch> {
        let index = Index::of(files);
        let mut found = Vec::new();
        for (path, file) in files {
            for flag in &file.flags {
                if flag.flags_itself || index.called(file, flag) {
                    found.push(ProjectMatch { path: (*path).to_owned(), span: Some(flag.span), message: self.message.clone() });
                }
            }
        }
        log::debug!("rule=flag-parameter-only-selects-branch files={} reported={}", files.len(), found.len());
        found
    }
}

impl ProjectCheck for FlagParameterCheck {
    fn project(&self, trees: &BTreeMap<String, SyntaxNode>) -> Vec<ProjectMatch> {
        let files: BTreeMap<&str, Summary> = trees.iter().map(|(path, root)| (path.as_str(), Summary::read(root))).collect();
        self.report(&files)
    }

    fn summaries(&self) -> Option<&dyn FileSummaries> {
        Some(self)
    }
}

impl FileSummaries for FlagParameterCheck {
    fn summarize(&self, root: &SyntaxNode) -> String {
        Summary::read(root).encode()
    }

    fn is_readable(&self, summary: &str) -> bool {
        Summary::decode(summary).is_some()
    }

    fn join(&self, summaries: &BTreeMap<String, String>) -> Vec<ProjectMatch> {
        let files: BTreeMap<&str, Summary> = summaries.iter().filter_map(|(path, summary)| Some((path.as_str(), Summary::decode(summary)?))).collect();
        self.report(&files)
    }
}

/// Where a call is written.
struct Site<'a> {
    file: &'a Summary,
    call: &'a Call,
}

impl Site<'_> {
    /// The namespaces the call is inside, innermost first, the global one last.
    fn enclosing_namespaces(&self) -> impl Iterator<Item = &str> {
        std::iter::successors(Some(self.call.namespace.as_str()), |inner| (!inner.is_empty()).then(|| inner.rsplit_once('.').map_or("", |(outer, _)| outer)))
    }

    /// Whether the call is in the type `owner`.
    fn enclosed_by(&self, owner: &Type) -> bool {
        self.call.enclosing.last() == Some(&owner.name) && self.call.namespace == owner.namespace
    }
}

/// The types of the project by name, and every literal call by what it calls with its file.
struct Index<'a> {
    types: HashMap<&'a str, Vec<&'a Type>>,
    calls: HashMap<&'a str, Vec<(&'a Summary, &'a Call)>>,
    constructions: Vec<(&'a Summary, &'a Call)>,
    global_usings: BTreeSet<&'a str>,
    global_statics: BTreeSet<&'a str>,
}

/// The method of a flag and the type that declares it.
struct Owner<'a> {
    declared: &'a Type,
    method: &'a Method,
}

impl<'a> Index<'a> {
    fn of(files: &'a BTreeMap<&str, Summary>) -> Self {
        let mut index = Self { types: HashMap::new(), calls: HashMap::new(), constructions: Vec::new(), global_usings: BTreeSet::new(), global_statics: BTreeSet::new() };
        for file in files.values() {
            for declared in &file.types {
                index.types.entry(&declared.name).or_default().push(declared);
            }
            for call in &file.calls {
                if call.target.constructs() {
                    index.constructions.push((file, call));
                } else {
                    index.calls.entry(&call.method).or_default().push((file, call));
                }
            }
            index.global_usings.extend(file.global_usings.iter().map(String::as_str));
            index.global_statics.extend(file.global_statics.iter().map(String::as_str));
        }
        index
    }

    /// Whether a call of the project passes a literal for `flag`, which `file` declares.
    fn called(&self, file: &'a Summary, flag: &Flag) -> bool {
        let Some(owner) = self.owner(file, flag) else { return false };
        let calls = if flag.constructor { Some(&self.constructions) } else { self.calls.get(flag.method.as_str()) };
        calls.into_iter().flatten().any(|&(file, call)| {
            if !reaches(&call.arguments, flag.index, &flag.name) || !self.binds(&owner, call) {
                return false;
            }
            let site = Site { file, call };
            if flag.constructor { self.constructs(&site, owner.declared) } else { self.receives(&site, &owner) }
        })
    }

    /// The type that declares the method of `flag`, when the project has one such type, whole or in
    /// parts.
    fn owner(&self, file: &'a Summary, flag: &Flag) -> Option<Owner<'a>> {
        let (declared, method) = flag.owner?;
        let declared = file.types.get(declared)?;
        let method = declared.methods.get(method)?;
        let parts: Vec<_> = self.parts(declared).collect();
        (parts.len() == 1 || parts.iter().all(|part| part.partial)).then_some(Owner { declared, method })
    }

    /// The declarations of the type `declared` names.
    fn parts(&self, declared: &'a Type) -> impl Iterator<Item = &'a Type> {
        self.types.get(declared.name.as_str()).into_iter().flatten().copied().filter(|part| part.namespace == declared.namespace)
    }

    /// Whether the method of `owner` is the one overload that can take the call.
    fn binds(&self, owner: &Owner<'a>, call: &Call) -> bool {
        let method = owner.method;
        let rivals = self.parts(owner.declared).flat_map(|part| &part.methods);
        takes(&method.parameters, &call.arguments) && rivals.filter(|m| m.name == method.name && m.constructor == method.constructor && takes(&m.parameters, &call.arguments)).count() == 1
    }

    /// Whether the type written at `site` as `written` is `owner`.
    fn means(&self, site: &Site<'_>, written: &str, owner: &Type) -> bool {
        let written = written.strip_prefix("global::").unwrap_or(written);
        if site.file.shadowed.contains(written.split('.').next().unwrap_or_default()) {
            return false;
        }
        let Some((prefix, name)) = written.rsplit_once('.') else { return written == owner.name && self.sees(site, owner) };
        name == owner.name && site.enclosing_namespaces().any(|outer| join(outer, prefix) == owner.namespace)
    }

    /// Whether the simple name of `owner` means it in the file of `site`: the innermost enclosing
    /// namespace that has a type of the name wins over the usings.
    fn sees(&self, site: &Site<'_>, owner: &Type) -> bool {
        let namespaces: BTreeSet<&str> = self.types.get(owner.name.as_str()).into_iter().flatten().map(|t| t.namespace.as_str()).collect();
        if let Some(inner) = site.enclosing_namespaces().find(|outer| !outer.is_empty() && namespaces.contains(outer)) {
            return inner == owner.namespace;
        }
        let imported: Vec<&str> = namespaces.iter().copied().filter(|n| n.is_empty() || site.file.usings.contains(*n) || self.global_usings.contains(n)).collect();
        imported == [owner.namespace.as_str()]
    }
}

/// Whether a call reaches the type that declares the method it names.
impl<'a> Index<'a> {
    /// Whether the receiver of the call of `site` is known to be the type of `owner`.
    fn receives(&self, site: &Site<'_>, owner: &Owner<'a>) -> bool {
        let method = &site.call.method;
        if site.file.shadowed.contains(method) {
            return false;
        }
        let is_static = owner.method.is_static;
        match &site.call.target {
            Target::Bare => site.enclosed_by(owner.declared) || is_static && self.imports(site, method, owner.declared),
            Target::Creation(created) => !is_static && self.means(site, created, owner.declared),
            Target::Receiver { written, .. } if is_static => written.as_ref().is_some_and(|written| self.means(site, written, owner.declared)),
            Target::Receiver { declared, .. } => self.declared_as(site, declared, owner.declared),
            Target::This | Target::Construct(_) => false,
        }
    }

    /// Whether a bare `method(..)` at `site` is the static one of `owner` that `using static`
    /// imports: no enclosing type has a member of the name.
    fn imports(&self, site: &Site<'_>, method: &str, owner: &Type) -> bool {
        let imported = site.file.statics.iter().map(String::as_str).chain(self.global_statics.iter().copied()).any(|written| means_fully(site, written, owner));
        imported && site.call.enclosing.iter().all(|own| !self.may_declare(own, method, &mut BTreeSet::new()))
    }

    /// Whether a type named `name` or one of its bases has a method `method`, or has a base the
    /// project does not declare.
    fn may_declare<'n>(&'n self, name: &'n str, method: &str, seen: &mut BTreeSet<&'n str>) -> bool {
        if !seen.insert(name) {
            return false;
        }
        let Some(declarations) = self.types.get(name) else { return !is_interface_name(name) };
        declarations.iter().any(|t| t.methods.iter().any(|m| m.name == method && !m.constructor) || t.bases.iter().any(|base| self.may_declare(base, method, seen)))
    }

    /// Whether the constructor call of `site` creates the type `owner`.
    fn constructs(&self, site: &Site<'_>, owner: &Type) -> bool {
        match &site.call.target {
            Target::This => site.enclosed_by(owner),
            Target::Construct(written) => self.means(site, written, owner),
            Target::Bare | Target::Creation(_) | Target::Receiver { .. } => false,
        }
    }

    /// Whether every declaration of the receiver says `owner`.
    fn declared_as(&self, site: &Site<'_>, declared: &[String], owner: &Type) -> bool {
        !declared.is_empty() && declared.iter().all(|written| self.means(site, written, owner))
    }
}

/// The type a `using static` names is written from the top or from an enclosing namespace.
fn means_fully(site: &Site<'_>, written: &str, owner: &Type) -> bool {
    let written = written.strip_prefix("global::").unwrap_or(written);
    site.enclosing_namespaces().any(|outer| join(outer, written) == join(&owner.namespace, &owner.name))
}

/// `IName`: a base an unqualified call cannot reach a member of.
fn is_interface_name(name: &str) -> bool {
    let mut letters = name.chars();
    letters.next() == Some('I') && letters.next().is_some_and(char::is_uppercase)
}
