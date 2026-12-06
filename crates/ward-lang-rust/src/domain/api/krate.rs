//! Rust's visibility applied to what the files declare: an item is API when it is `pub` and every
//! module on its path is `pub` down from a crate root; a `pub use` of a known item adds it under the
//! imported name.

use super::decls::{Decls, Item, Use};
use std::collections::{BTreeMap, HashMap, HashSet};
use ward_analysis_api::domain::api::{ApiMember, ApiType, ApiTypeKind, ApiVisibility};

const TOP_LEVEL: &str = "<top-level>";
const SEPARATOR: char = '.';

/// The declarations of a crate and the modules that are crate roots.
pub(super) struct Crate<'d> {
    decls: &'d Decls,
    roots: HashSet<String>,
    modules: HashMap<&'d str, bool>,
}

impl<'d> Crate<'d> {
    pub(super) fn new(decls: &'d Decls, roots: HashSet<String>) -> Self {
        let mut modules: HashMap<&str, bool> = HashMap::new();
        for module in &decls.modules {
            *modules.entry(module.path.as_str()).or_default() |= module.public;
        }
        Self { decls, roots, modules }
    }

    /// The types of the API, with the free functions of each module as one type.
    pub(super) fn types(&self) -> Vec<ApiType> {
        let mut found: BTreeMap<String, ApiType> = BTreeMap::new();
        let mut tops: BTreeMap<String, Vec<ApiMember>> = BTreeMap::new();
        let all: HashMap<String, &Item> =
            self.decls.items.iter().map(|item| (name(&item.module, &item.api.name), item)).collect();
        for item in self.decls.items.iter().filter(|item| item.public && self.exposed(&item.module)) {
            found.entry(name(&item.module, &item.api.name)).or_insert_with(|| self.with_impls(item));
        }
        for top in self.decls.tops.iter().filter(|top| top.public && self.exposed(&top.module)) {
            tops.entry(top.module.clone()).or_default().push(top.member.clone());
        }
        for re_export in self.decls.uses.iter().filter(|re_export| self.exposed(&re_export.module)) {
            self.reexport(re_export, &all, &mut found, &mut tops);
        }
        for (module, members) in tops {
            found.insert(name(&module, TOP_LEVEL), top_level(&module, members));
        }
        let mut types: Vec<ApiType> = found.into_values().collect();
        types.sort_by(|a, b| a.name.cmp(&b.name));
        types
    }

    fn exposed(&self, module: &str) -> bool {
        if self.roots.contains(module) {
            return true;
        }
        module.rfind(SEPARATOR).is_some_and(|dot| {
            dot > 0 && self.modules.get(module).copied().unwrap_or(false) && self.exposed(&module[..dot])
        })
    }

    fn with_impls(&self, item: &Item) -> ApiType {
        let mut members = item.api.members.clone();
        self.decls
            .impls
            .iter()
            .filter(|block| block.module == item.module && block.name == item.api.name)
            .flat_map(|block| &block.members)
            .filter(|member| member.visibility == ApiVisibility::Public)
            .for_each(|member| members.push(member.clone()));
        ApiType { name: name(&item.module, &item.api.name), members, ..item.api.clone() }
    }

    fn reexport(
        &self,
        re_export: &Use,
        all: &HashMap<String, &Item>,
        found: &mut BTreeMap<String, ApiType>,
        tops: &mut BTreeMap<String, Vec<ApiMember>>,
    ) {
        let target = resolve(&re_export.module, &re_export.target);
        let alias = name(&re_export.module, &re_export.alias);
        if let Some(item) = all.get(&target) {
            found.entry(alias.clone()).or_insert_with(|| ApiType { name: alias, ..self.with_impls(item) });
            return;
        }
        let Some((module, simple)) = target.rsplit_once(SEPARATOR).filter(|(module, _)| !module.is_empty()) else {
            return;
        };
        for top in self.decls.tops.iter().filter(|top| top.module == module && top.member.name == simple) {
            let renamed = ApiMember { name: re_export.alias.clone(), ..top.member.clone() };
            tops.entry(re_export.module.clone()).or_default().push(renamed);
        }
    }
}

/// The dotted name of the item at `path`, a `use` path written in `module`.
fn resolve(module: &str, path: &[String]) -> String {
    let mut base = module;
    let mut index = 0;
    if path.first().is_some_and(|first| first == "crate") {
        base = module.split(SEPARATOR).next().unwrap_or(module);
        index = 1;
    }
    while index < path.len() && (path[index] == "self" || path[index] == "super") {
        if path[index] == "super" {
            base = base.rsplit_once(SEPARATOR).map_or(base, |(parent, _)| parent);
        }
        index += 1;
    }
    format!("{base}{SEPARATOR}{}", path[index..].join("."))
}

fn name(module: &str, simple: &str) -> String {
    format!("{module}{SEPARATOR}{simple}")
}

fn top_level(module: &str, mut members: Vec<ApiMember>) -> ApiType {
    // The location of the first member in declaration order, as 0.12.x takes it before sorting.
    let location = members[0].location.clone();
    members.sort_by_key(ApiMember::id);
    ApiType {
        name: name(module, TOP_LEVEL),
        kind: ApiTypeKind::Object,
        visibility: ApiVisibility::Public,
        is_final: true,
        is_sealed: false,
        is_abstract: false,
        type_parameters: Vec::new(),
        supertypes: Vec::new(),
        members,
        location,
    }
}
