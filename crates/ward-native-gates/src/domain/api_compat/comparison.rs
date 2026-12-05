//! Compares the API at a baseline with the API now.

use super::change::{ApiChange, REMOVED};
use super::index::ApiIndex;
use super::members::MemberComparison;
use super::signatures;
use std::collections::HashSet;
use ward_analysis_api::domain::api::{ApiMemberKind, ApiType, ApiTypeKind, ApiVisibility};

/// The incompatible changes of the baseline types in `in_scope`, sorted by place and kind.
#[must_use]
pub fn compare(baseline: &[ApiType], current: &[ApiType], in_scope: &dyn Fn(&str) -> bool) -> Vec<ApiChange> {
    let before = ApiIndex::new(baseline);
    let after = ApiIndex::new(current);
    let comparison = Comparison { before: &before, after: &after };
    let mut changes = Vec::new();
    for old in baseline
        .iter()
        .filter(|t| in_scope(&t.name) && before.is_api(&t.name))
    {
        comparison.compare_type(old, &mut changes);
    }
    changes.sort_by(|a, b| {
        (&a.location.path, a.location.line, a.location.column, &a.kind, &a.type_name, &a.member, &a.before)
            .cmp(&(&b.location.path, b.location.line, b.location.column, &b.kind, &b.type_name, &b.member, &b.before))
    });
    changes
}

struct Comparison<'a, 'b> {
    before: &'b ApiIndex<'a>,
    after: &'b ApiIndex<'a>,
}

impl Comparison<'_, '_> {
    fn compare_type(&self, old: &ApiType, changes: &mut Vec<ApiChange>) {
        let Some(now) = self.after.find(&old.name) else {
            changes.push(ApiChange {
                kind: "type-removed".to_owned(),
                type_name: old.name.clone(),
                member: String::new(),
                before: signatures::of(old),
                after: REMOVED.to_owned(),
                location: old.location.clone(),
            });
            return;
        };
        if !self.after.is_api(&now.name) || now.visibility.less_visible_than(old.visibility) {
            type_change("type-less-visible", old, now, changes);
        } else if now.kind == old.kind {
            self.compare_shape(old, now, changes);
            let members = MemberComparison { before: self.before, after: self.after };
            members.compare(old, now, changes);
        } else {
            type_change("type-kind-changed", old, now, changes);
        }
    }

    fn compare_shape(&self, old: &ApiType, now: &ApiType, changes: &mut Vec<ApiChange>) {
        if old.extendable() && (now.is_final || now.is_sealed) {
            type_change("type-now-final", old, now, changes);
        }
        if old.kind == ApiTypeKind::Class && instantiable(old) && now.is_abstract {
            type_change("type-now-abstract", old, now, changes);
        }
        if signatures::type_parameters_differ(&old.type_parameters, &now.type_parameters) {
            type_change("type-parameters-changed", old, now, changes);
        }
        let remaining: HashSet<String> = self.after.supertype_names(now).into_iter().collect();
        let all_before = self.before.supertype_names(old);
        let removed: HashSet<&String> = all_before.iter().filter(|n| !remaining.contains(*n)).collect();
        for supertype in &old.supertypes {
            if removed.contains(&supertype.erasure) {
                removed_supertype(old, now, &supertype.erasure, changes);
            }
        }
        for name in all_before.iter().filter(|n| removed.contains(n)) {
            if !old.supertypes.iter().any(|s| &s.erasure == name) {
                removed_supertype(old, now, name, changes);
            }
        }
    }
}

fn instantiable(type_: &ApiType) -> bool {
    !type_.is_abstract
        && type_.members.iter().any(|m| {
            m.kind == ApiMemberKind::Constructor && m.visibility == ApiVisibility::Public
        })
}

fn type_change(kind: &str, old: &ApiType, now: &ApiType, changes: &mut Vec<ApiChange>) {
    changes.push(ApiChange {
        kind: kind.to_owned(),
        type_name: old.name.clone(),
        member: String::new(),
        before: signatures::of(old),
        after: signatures::of(now),
        location: now.location.clone(),
    });
}

fn removed_supertype(old: &ApiType, now: &ApiType, name: &str, changes: &mut Vec<ApiChange>) {
    changes.push(ApiChange {
        kind: "supertype-removed".to_owned(),
        type_name: old.name.clone(),
        member: String::new(),
        before: format!("{} : {name}", signatures::of(old)),
        after: signatures::of(now),
        location: now.location.clone(),
    });
}
