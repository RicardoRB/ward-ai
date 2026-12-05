//! The alternatives of a schema: `oneOf` and `anyOf` members that went, `allOf` that came.
use super::{SchemaChange, SchemaSides};
use crate::domain::breaking::same_nodes;
use crate::domain::document::DocNode;

/// A list of `keyword` in which `from` has a member that `other` lacks.
struct Member<'a> {
    keyword: &'static str,
    kind: &'static str,
    list_kind: &'static str,
    from: &'a DocNode,
    other: &'a DocNode,
}

impl Member<'_> {
    fn change(&self, revision: &DocNode) -> Option<SchemaChange> {
        let members = self.from.get(self.keyword)?;
        let remaining = self.other.get(self.keyword)?;
        if !missing(members, remaining) {
            return None;
        }
        let plain = is_plain(members) && is_plain(remaining);
        let at = revision.get(self.keyword).unwrap_or(revision);
        Some(SchemaChange::new(if plain { self.list_kind } else { self.kind }, at))
    }
}

/// The composition changes of one schema pair.
pub fn changes(sides: &SchemaSides, base: &DocNode, revision: &DocNode) -> Vec<SchemaChange> {
    let members = if sides.request() {
        request_members(base, revision)
    } else {
        response_members(base, revision)
    };
    members
        .iter()
        .filter_map(|member| member.change(revision))
        .collect()
}

fn request_members<'a>(base: &'a DocNode, revision: &'a DocNode) -> Vec<Member<'a>> {
    let list = "list-of-types-narrowed";
    vec![
        member("oneOf", "one-of-removed", list, base, revision),
        member("anyOf", "any-of-removed", list, base, revision),
        member("allOf", "all-of-added", "all-of-added", revision, base),
    ]
}

fn response_members<'a>(base: &'a DocNode, revision: &'a DocNode) -> Vec<Member<'a>> {
    let list = "list-of-types-widened";
    vec![
        member("oneOf", "one-of-added", list, revision, base),
        member("anyOf", "any-of-added", list, revision, base),
    ]
}

fn member<'a>(
    keyword: &'static str,
    kind: &'static str,
    list_kind: &'static str,
    from: &'a DocNode,
    other: &'a DocNode,
) -> Member<'a> {
    Member {
        keyword,
        kind,
        list_kind,
        from,
        other,
    }
}

/// Whether every member of a list is a schema that only names a type.
fn is_plain(members: &DocNode) -> bool {
    members.items.iter().all(|member| {
        member.entries.len() == 1 && member.get("type").is_some_and(DocNode::is_scalar)
    })
}

fn missing(members: &DocNode, remaining: &DocNode) -> bool {
    members
        .items
        .iter()
        .any(|member| remaining.items.iter().all(|other| !same_nodes::equal(member, other)))
}
