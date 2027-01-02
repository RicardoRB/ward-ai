//! The rules on shared access signatures of Azure Storage: `account-shared-access-signature`, a
//! signature built with `AccountSasBuilder`, which grants access across the services of an account
//! and cannot be bound to a stored access policy; and `shared-access-signature-without-policy`, a
//! `BlobSasBuilder` signed with the account key whose `Identifier` (the stored access policy that
//! can be changed or revoked) is never set in the body that creates the builder. Signing with a
//! user delegation key is not reported, and a builder that the body did not create is not followed.

use super::library::{call_of, core, is_type, type_of};
use super::scope_values::{assigned_values, scopes, value_of, walk};
use crate::domain::syntax::{is_assignment, text};
use ward_analysis_api::domain::ir::{Span, SyntaxNode};
use ward_analysis_api::domain::types::UnitTypeFacts;
use super::Entry;
use ward_analysis_api::domain::types::FactKind;

/// The typed rules of this module, by name.
pub(super) const RULES: &[(&str, Entry)] = &[
    ("account-shared-access-signature", (KINDS, &[FactKind::Type], account_signature)),
    ("shared-access-signature-without-policy", (KINDS, &[FactKind::Type, FactKind::Call], without_policy)),
];

pub(super) const KINDS: &[&str] = &["primary_expression", "simple_name", "object_creation_expression"];
const ACCOUNT_BUILDER: &str = "Azure.Storage.Sas.AccountSasBuilder";
const BLOB_BUILDER: &str = "Azure.Storage.Sas.BlobSasBuilder";
const SHARED_KEY: &str = "Azure.Storage.StorageSharedKeyCredential";

pub(super) fn account_signature(root: &SyntaxNode, types: &UnitTypeFacts) -> Vec<Span> {
    let mut found = Vec::new();
    collect(root, &mut |node| {
        if node.kind == "object_creation_expression" && is_type(type_of(types, node), ACCOUNT_BUILDER) {
            found.push(node.span);
        }
    });
    found
}

fn collect<'a>(node: &'a SyntaxNode, visit: &mut dyn FnMut(&'a SyntaxNode)) {
    visit(node);
    node.children.iter().for_each(|c| collect(c, visit));
}

pub(super) fn without_policy(root: &SyntaxNode, types: &UnitTypeFacts) -> Vec<Span> {
    let mut found = Vec::new();
    for scope in scopes(root) {
        let created = assigned_values(scope);
        walk(scope, &mut |node| {
            if signs_with_account_key(node, types) && receiver_lacks_policy(node, scope, &created, types) {
                found.push(node.span);
            }
        });
    }
    found
}

/// A call of `ToSasQueryParameters` of a blob builder that takes the account key credential first.
fn signs_with_account_key(node: &SyntaxNode, types: &UnitTypeFacts) -> bool {
    call_of(types, node, BLOB_BUILDER).is_some_and(|t| t.name == "ToSasQueryParameters" && t.parameters.first().is_some_and(|p| p.name == SHARED_KEY))
}

/// Whether the builder the call is made on is created in the body, with no `Identifier` given.
fn receiver_lacks_policy(call: &SyntaxNode, scope: &SyntaxNode, created: &[(String, Vec<&SyntaxNode>)], types: &UnitTypeFacts) -> bool {
    let Some(receiver) = call.children.first().and_then(|callee| callee.children.first()).map(core) else { return false };
    if receiver.kind == "object_creation_expression" {
        return is_type(type_of(types, receiver), BLOB_BUILDER) && !text(receiver).contains("Identifier");
    }
    let name = text(receiver);
    let Some((_, values)) = created.iter().find(|(known, _)| *known == name) else { return false };
    let builds = values.iter().all(|v| {
        let value = value_of(v);
        value.kind == "object_creation_expression" && is_type(type_of(types, value), BLOB_BUILDER) && !text(value).contains("Identifier")
    });
    builds && !sets_identifier(scope, &name)
}

fn sets_identifier(scope: &SyntaxNode, name: &str) -> bool {
    let target = format!("{name}.Identifier");
    let mut sets = false;
    walk(scope, &mut |node| sets |= is_assignment(node) && text(&node.children[0]) == target);
    sets
}
