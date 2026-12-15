//! The kind of change between a member and its revision, if the change breaks callers.

use super::signatures::{bounds, parameter_keys};
use ward_analysis_api::domain::api::{ApiMember, ApiMemberKind, ApiModifier, ApiType};

pub(super) fn of(old: &ApiType, member: &ApiMember, current: &ApiMember) -> Option<&'static str> {
    if current.visibility.less_visible_than(member.visibility) {
        return Some("member-less-visible");
    }
    if current.modifiers.has(ApiModifier::Static) != member.modifiers.has(ApiModifier::Static) {
        return Some("static-changed");
    }
    shape(member, current)
        .or_else(|| inheritance(old, member, current))
        .or_else(|| source_kind(member, current))
}

fn source_kind(member: &ApiMember, current: &ApiMember) -> Option<&'static str> {
    if member.kind == ApiMemberKind::Field {
        return None;
    }
    if nullability_narrowed(member, current) {
        return Some("nullability-narrowed");
    }
    default_removed(member, current).then_some("default-argument-removed")
}

fn nullability_narrowed(member: &ApiMember, current: &ApiMember) -> bool {
    let returns = member.kind == ApiMemberKind::Method
        && !member.type_ref.nullable
        && current.type_ref.nullable;
    returns
        || member
            .parameters
            .iter()
            .zip(&current.parameters)
            .any(|(old, now)| old.type_ref.nullable && !now.type_ref.nullable)
}

fn default_removed(member: &ApiMember, current: &ApiMember) -> bool {
    member
        .parameters
        .iter()
        .zip(&current.parameters)
        .any(|(old, now)| old.has_default && !now.has_default)
}

fn shape(member: &ApiMember, current: &ApiMember) -> Option<&'static str> {
    let method = member.kind != ApiMemberKind::Field;
    if !member.type_ref.is_inferred()
        && !current.type_ref.is_inferred()
        && member.type_ref.key != current.type_ref.key
    {
        return Some(if method { "return-type-changed" } else { "field-type-changed" });
    }
    (method && signature_changed(member, current)).then_some("signature-changed")
}

fn signature_changed(member: &ApiMember, current: &ApiMember) -> bool {
    parameter_keys(&member.parameters) != parameter_keys(&current.parameters)
        || member.modifiers.has(ApiModifier::Varargs) != current.modifiers.has(ApiModifier::Varargs)
        || bounds(&member.type_parameters) != bounds(&current.type_parameters)
}

fn inheritance(old: &ApiType, member: &ApiMember, current: &ApiMember) -> Option<&'static str> {
    if member.kind == ApiMemberKind::Field {
        return (!member.modifiers.has(ApiModifier::Final) && current.modifiers.has(ApiModifier::Final)).then_some("field-now-final");
    }
    if member.kind == ApiMemberKind::Method && old.extendable() {
        if !member.modifiers.has(ApiModifier::Abstract) && current.modifiers.has(ApiModifier::Abstract) {
            return Some("method-now-abstract");
        }
        return (!member.modifiers.has(ApiModifier::Final) && current.modifiers.has(ApiModifier::Final)).then_some("method-now-final");
    }
    None
}
