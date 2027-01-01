//! What the project checks read of one file: module references, exports, imports, the names it
//! writes, the tags of its declarations, the uses of the names it imports and what each check needs
//! beyond them. It depends on nothing but the syntax tree of the file, never on another file, a
//! path or a manifest, so the engine keeps it in the cache and every check joins the facts of all
//! files.

mod codec;
mod occurs;
mod words;

pub(in crate::domain::checks) use codec::{decode, encode};
pub use words::Words;

use crate::domain::checks::project::env_vars;
use crate::domain::checks::smells::{flag_callers, flag_parameter};
use crate::domain::project::aliases::{ExportAlias, export_aliases};
use crate::domain::project::dynamic_paths::{Template, templates};
use crate::domain::project::identifier_counts;
use crate::domain::project::imports::{ImportedName, imported_names};
use crate::domain::project::jsdoc::{Tags, declaration_tags, public_names};
use crate::domain::project::loads::loads;
use crate::domain::project::members::{MemberUsage, declared_members, member_usages};
use crate::domain::project::modules::{ModuleFacts, Symbol, scan};
use crate::domain::project::started::started_commands;
use crate::domain::project::usage::generated_imports;
use std::collections::{BTreeMap, BTreeSet};
use ward_analysis_api::domain::ir::{Span, SyntaxNode};

const DEFAULT: &str = "default";
const NAMESPACE_IMPORT: &str = "*";
const MEMBER_KEYWORDS: [&str; 2] = ["enum", "namespace"];

/// The facts of one file.
#[derive(Debug, Default)]
pub struct FileFacts {
    /// The module specifiers, exports and export kinds; the top-level names are not kept.
    pub modules: ModuleFacts,
    /// The imported bindings.
    pub imports: Vec<ImportedName>,
    /// The import locals that the file declares again, which no call is followed through.
    pub shadowed: BTreeSet<String>,
    /// How many times each identifier is written.
    pub identifiers: BTreeMap<String, usize>,
    /// The other words and strings the file writes.
    pub words: Words,
    /// Whether the exports cannot be read from the names alone.
    pub opaque: bool,
    /// The local bindings exported under a name.
    pub aliases: Vec<ExportAlias>,
    /// The JSDoc tags of the top-level declarations.
    pub tags: BTreeMap<String, Tags>,
    /// The environment variables read, with the span of each name.
    pub env_reads: Vec<(String, Span)>,
    /// The packages of the imports written inside literals.
    pub generated: BTreeSet<String>,
    /// The command lines the file starts as processes.
    pub started: BTreeSet<String>,
    /// The specifiers of the files loaded other than by import.
    pub loads: BTreeSet<String>,
    /// The top-level declarations a comment tags `@public` or `@beta`.
    pub public: BTreeSet<String>,
    /// The computed module references.
    pub templates: Vec<Template>,
    /// How the file uses each import local and each exported enum or namespace it declares; a
    /// name it uses in no way has no entry.
    pub usage: BTreeMap<String, MemberUsage>,
    /// The members of each exported enum and namespace, by name.
    pub members: BTreeMap<String, Vec<Symbol>>,
    /// The uses of each name that an import or a tagged declaration of the file binds.
    pub uses: BTreeMap<String, NameUses>,
    /// The boolean parameters that only pick a branch.
    pub flags: Vec<Flag>,
    /// The names the file passes on from another module.
    pub passed: Passed,
    /// The argument positions at which a literal is passed, by what the call names.
    pub calls: BTreeMap<Callee, BTreeSet<usize>>,
}

/// How a name that an import or a tagged declaration binds is written in its file.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct NameUses {
    /// How many times it is written as something else than a reference or a property.
    pub others: usize,
    /// Its references, in source order.
    pub references: Vec<NameReference>,
}

/// One reference of a name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NameReference {
    /// Where the name is written.
    pub span: Span,
    /// The member of `name.member`, when the reference is followed by one.
    pub member: Option<Symbol>,
}

/// A function or method whose one boolean parameter only picks a branch.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Flag {
    /// The name of the parameter.
    pub name: String,
    /// Where the parameter is written.
    pub span: Span,
    /// The position of the parameter.
    pub index: usize,
    /// The names other files import it under, those of its class for a method.
    pub exports: Vec<String>,
    /// The name of the method, none for a function.
    pub method: Option<String>,
    /// Whether a call of its own file passes a literal.
    pub here: bool,
}

/// The names a file passes on from another module.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Passed {
    /// `(as, member, specifier)`.
    pub named: Vec<(String, String, String)>,
    /// The modules of its `export * from`.
    pub stars: Vec<String>,
    /// `(as, specifier)` of its `export * as name from`.
    pub namespaces: Vec<(String, String)>,
}

/// What a call names, as far as its own file tells.
#[derive(Debug, Clone, Default, PartialEq, Eq, PartialOrd, Ord)]
pub struct Callee {
    /// The name called, or the one-word receiver of the method.
    pub receiver: Option<String>,
    /// The class of the receiver: of `new C(..)`, or the one every declaration of it says.
    pub class: Option<String>,
    /// The method, none for a direct call of `receiver`.
    pub method: Option<String>,
}

impl FileFacts {
    /// The facts of the file whose tree is `tree`.
    #[must_use]
    pub fn read(tree: &SyntaxNode) -> Self {
        let mut modules = scan(tree);
        modules.declared.clear();
        let imports = imported_names(tree);
        let tags = declaration_tags(tree);
        let occurs::Occurs { uses, shadowed } = occurs::read(tree, &imports, &tags);
        let exported: Vec<(&str, &str)> = modules
            .kinds
            .iter()
            .filter(|(_, kind)| MEMBER_KEYWORDS.contains(&kind.as_str()))
            .map(|(name, kind)| (name.as_str(), kind.as_str()))
            .collect();
        let wanted: BTreeSet<&str> = imports.iter().map(|import| import.local.as_str()).chain(exported.iter().map(|(name, _)| *name)).collect();
        let usage = member_usages(tree, &wanted);
        let members = exported.iter().map(|(name, kind)| ((*name).to_owned(), declared_members(tree, name, kind))).collect();
        let identifiers = identifier_counts(tree);
        let words = Words::read(tree, &identifiers);
        let unshadowed: Vec<&ImportedName> = imports.iter().filter(|import| !shadowed.contains(&import.local)).collect();
        Self {
            started: started_commands(tree, &imports, modules.specifiers.iter().map(|module| module.specifier.as_str())),
            opaque: words::is_opaque(tree),
            aliases: export_aliases(tree),
            env_reads: env_vars::reads(tree),
            generated: generated_imports(tree),
            loads: loads(tree, &imports),
            public: public_names(tree),
            templates: templates(tree),
            flags: flag_parameter::flags(tree),
            passed: flag_callers::passed_on(tree, &imports),
            calls: flag_callers::calls(tree, &unshadowed),
            modules,
            imports,
            shadowed,
            identifiers,
            words,
            tags,
            usage,
            members,
            uses,
        }
    }

    /// Whether the file writes `name` as a word or a string literal.
    #[must_use]
    pub fn writes(&self, name: &str) -> bool {
        self.identifiers.contains_key(name) || self.words.holds(name)
    }
}
