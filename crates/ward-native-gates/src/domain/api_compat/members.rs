//! Changes to the members of a type that is in both APIs.

use super::change::{ApiChange, REMOVED};
use super::index::{ApiIndex, member};
use super::kinds;
use ward_analysis_api::domain::api::{ApiMember, ApiMemberKind, ApiModifier, ApiType};

const OBJECT_METHODS: [&str; 9] = [
    "toString()",
    "hashCode()",
    "equals(java.lang.Object)",
    "getClass()",
    "notify()",
    "notifyAll()",
    "wait()",
    "wait(long)",
    "wait(long,int)",
];

pub(super) struct MemberComparison<'a, 'b> {
    pub before: &'b ApiIndex<'a>,
    pub after: &'b ApiIndex<'a>,
}

impl MemberComparison<'_, '_> {
    pub(super) fn compare(&self, old: &ApiType, now: &ApiType, changes: &mut Vec<ApiChange>) {
        for found in old.members.iter().filter(|m| old.exposes(m)) {
            self.compare_member(old, now, found, changes);
        }
        for added in &now.members {
            if old.extendable() && now.exposes(added) && added.modifiers.has(ApiModifier::Abstract) {
                self.added_abstract(old, added, changes);
            }
        }
    }

    fn compare_member(&self, old: &ApiType, now: &ApiType, found: &ApiMember, out: &mut Vec<ApiChange>) {
        let Some(current) = member(now, &found.id()) else {
            self.removed(old, now, found, out);
            return;
        };
        if let Some(kind) = kinds::of(old, found, current) {
            out.push(ApiChange {
                kind: kind.to_owned(),
                type_name: old.name.clone(),
                member: found.name.clone(),
                before: found.signature(),
                after: current.signature(),
                location: current.location.clone(),
            });
        }
    }

    fn removed(&self, old: &ApiType, now: &ApiType, found: &ApiMember, out: &mut Vec<ApiChange>) {
        let moved_up = found.kind == ApiMemberKind::Method
            && self.after.inherits_api_member(now, &found.id());
        if moved_up || inherited_from_object(found) {
            return;
        }
        out.push(ApiChange {
            kind: "member-removed".to_owned(),
            type_name: old.name.clone(),
            member: found.name.clone(),
            before: found.signature(),
            after: REMOVED.to_owned(),
            location: now.location.clone(),
        });
    }

    fn added_abstract(&self, old: &ApiType, added: &ApiMember, out: &mut Vec<ApiChange>) {
        let id = added.id();
        if member(old, &id).is_some() || self.before.inherits_api_member(old, &id) {
            return;
        }
        out.push(ApiChange {
            kind: "abstract-method-added".to_owned(),
            type_name: old.name.clone(),
            member: added.name.clone(),
            before: "none".to_owned(),
            after: added.signature(),
            location: added.location.clone(),
        });
    }
}

fn inherited_from_object(found: &ApiMember) -> bool {
    found.kind == ApiMemberKind::Method
        && !found.modifiers.has(ApiModifier::Static)
        && OBJECT_METHODS.contains(&found.id().as_str())
}
