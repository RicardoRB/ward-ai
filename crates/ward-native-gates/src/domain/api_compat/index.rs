//! A set of API types by name: which are API, and what a type inherits.

use std::collections::{HashMap, HashSet, VecDeque};
use ward_analysis_api::domain::api::{ApiMember, ApiType};

pub(super) struct ApiIndex<'a> {
    types: HashMap<&'a str, &'a ApiType>,
    api: HashMap<&'a str, bool>,
}

impl<'a> ApiIndex<'a> {
    pub(super) fn new(declared: &'a [ApiType]) -> Self {
        let types: HashMap<&str, &ApiType> =
            declared.iter().map(|t| (t.name.as_str(), t)).collect();
        let mut by_length: Vec<&ApiType> = declared.iter().collect();
        by_length.sort_by_key(|t| t.name.chars().map(char::len_utf16).sum::<usize>());
        let mut api: HashMap<&str, bool> = HashMap::new();
        for type_ in by_length {
            let is_api = compute_api(type_, &types, &api);
            api.insert(type_.name.as_str(), is_api);
        }
        Self { types, api }
    }

    pub(super) fn find(&self, name: &str) -> Option<&'a ApiType> {
        self.types.get(name).copied()
    }

    pub(super) fn is_api(&self, name: &str) -> bool {
        self.api.get(name).copied().unwrap_or(false)
    }

    /// The erased names of every supertype, nearest first.
    pub(super) fn supertype_names(&self, type_: &ApiType) -> Vec<String> {
        let mut found: Vec<String> = Vec::new();
        let mut seen: HashSet<String> = HashSet::new();
        let mut pending: VecDeque<&ApiType> = VecDeque::from([type_]);
        while let Some(next) = pending.pop_front() {
            for supertype in &next.supertypes {
                if seen.insert(supertype.erasure.clone()) {
                    found.push(supertype.erasure.clone());
                    pending.extend(self.find(&supertype.erasure));
                }
            }
        }
        found
    }

    pub(super) fn inherits_api_member(&self, type_: &ApiType, id: &str) -> bool {
        self.supertype_names(type_)
            .iter()
            .filter(|name| self.is_api(name))
            .filter_map(|name| self.find(name))
            .any(|supertype| {
                supertype
                    .members
                    .iter()
                    .any(|m| m.id() == id && supertype.exposes(m))
            })
    }
}

fn compute_api(type_: &ApiType, types: &HashMap<&str, &ApiType>, api: &HashMap<&str, bool>) -> bool {
    if !type_.is_visible() {
        return false;
    }
    let enclosing = type_.name.rfind('.').map_or("", |dot| &type_.name[..dot]);
    !types.contains_key(enclosing) || api.get(enclosing).copied().unwrap_or(false)
}

pub(super) fn member<'a>(type_: &'a ApiType, id: &str) -> Option<&'a ApiMember> {
    type_.members.iter().find(|m| m.id() == id)
}
