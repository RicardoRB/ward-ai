//! Calls whose result is dropped on purpose: `hashCode()` run for its work, a `parse` or
//! `valueOf` run to see that a text is accepted, and a call that a mocking library records or
//! verifies.
use crate::domain::checks::jnodes::{imported, kids, resolves};
use std::collections::BTreeSet;
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_api::domain::types::{CallTarget, TypeRef, UnitTypeFacts};
use ward_analysis_engine::domain::check::text;

const EXPRESSION: &str = "expression";
const METHOD_CALL: &str = "methodCall";
/// The classes whose `parse` and `valueOf` methods reject a text by throwing.
const PARSING: [&str; 8] = [
    "java.lang.Byte",
    "java.lang.Short",
    "java.lang.Integer",
    "java.lang.Long",
    "java.lang.Float",
    "java.lang.Double",
    "java.math.BigInteger",
    "java.math.BigDecimal",
];
const TEXTS: [&str; 2] = ["java.lang.String", "java.lang.CharSequence"];
const EASYMOCK: &str = "org.easymock.EasyMock";
const RECORDS: &str = "expectLastCall";
const MOCKITO: [&str; 2] = ["org.mockito.Mockito", "org.mockito.BDDMockito"];
const IN_ORDER: &str = "org.mockito.InOrder";
const STUBBINGS: [&str; 6] = ["doReturn", "doThrow", "doAnswer", "doNothing", "doCallRealMethod", "when"];

/// Whether a dropped result of this call is a way to use it: `hashCode()`, or a static method
/// that parses a text and throws when it cannot. `valueOf` of a number cannot fail and is not one.
pub(crate) fn run_for_its_work(target: &CallTarget) -> bool {
    if target.name == "hashCode" {
        return target.parameters.is_empty() && !target.is_static;
    }
    let parses = target.name == "valueOf" || target.name.starts_with("parse");
    let owner = target.declaring_type.as_ref().map_or("", |owner| owner.name.as_str());
    parses
        && target.is_static
        && (PARSING.contains(&owner) || owner.starts_with("java.time."))
        && target.parameters.first().is_some_and(is_text)
}

fn is_text(ty: &TypeRef) -> bool {
    ty.array_depth == 0 && TEXTS.contains(&ty.name.as_str())
}

/// The imports of one file.
pub(super) struct Mocks {
    types: BTreeSet<String>,
    statics: BTreeSet<String>,
}

impl Mocks {
    pub(super) fn of(root: &SyntaxNode) -> Self {
        let statics = kids(root, "importDeclaration")
            .into_iter()
            .filter(|declaration| declaration.child("'static'").is_some())
            .filter_map(|declaration| {
                let written = text(declaration.child("qualifiedName")?);
                Some(if declaration.child("'*'").is_some() {
                    format!("{written}.*")
                } else {
                    written
                })
            })
            .collect();
        Self {
            types: imported(root),
            statics,
        }
    }

    /// Whether the call of the statement is recorded or verified: the statement after it in the
    /// same block calls EasyMock's `expectLastCall`, or its receiver is what Mockito's `verify`
    /// or a `do...().when(mock)` gives back.
    pub(super) fn records(
        &self,
        call: &SyntaxNode,
        next: Option<&SyntaxNode>,
        types: &UnitTypeFacts,
    ) -> bool {
        self.on_mockito(call, types) || next.is_some_and(|statement| self.expects_last(statement, types))
    }

    fn expects_last(&self, statement: &SyntaxNode, types: &UnitTypeFacts) -> bool {
        let mut at = statement.child("statement").and_then(|inner| inner.child(EXPRESSION));
        while let Some(expression) = at {
            if called(expression).is_some_and(|name| name == RECORDS) {
                return self.comes_from(expression, RECORDS, &[EASYMOCK], types);
            }
            at = receiver(expression);
        }
        false
    }

    /// Whether the receiver of `call` is `verify(mock)` or `doReturn(x).when(mock)`.
    fn on_mockito(&self, call: &SyntaxNode, types: &UnitTypeFacts) -> bool {
        let Some(proxy) = receiver(call) else {
            return false;
        };
        match called(proxy).as_deref() {
            Some("verify") => self.verifies(proxy, types),
            Some("when") => receiver(proxy).is_some_and(|stubbing| {
                called(stubbing).is_some_and(|name| {
                    STUBBINGS.contains(&name.as_str()) && self.comes_from(stubbing, &name, &MOCKITO, types)
                })
            }),
            _ => false,
        }
    }

    fn verifies(&self, proxy: &SyntaxNode, types: &UnitTypeFacts) -> bool {
        self.comes_from(proxy, "verify", &MOCKITO, types)
            || (receiver(proxy).is_some() && resolves(&self.types, "InOrder", IN_ORDER))
    }

    /// Whether the call of `method` belongs to one of `owners`: by its resolved declaring type,
    /// and when that is unknown, by the written qualifier or the static import.
    fn comes_from(&self, call: &SyntaxNode, method: &str, owners: &[&str], types: &UnitTypeFacts) -> bool {
        let declaring = types
            .call_target(&call.span)
            .and_then(|target| target.declaring_type.as_ref());
        if let Some(declaring) = declaring {
            return owners.contains(&declaring.name.as_str()) || declaring.name.starts_with("org.mockito.stubbing.");
        }
        owners.iter().any(|owner| {
            let simple = owner.rsplit('.').next().unwrap_or(owner);
            match receiver(call) {
                Some(qualifier) => {
                    let written = text(qualifier);
                    written == *owner || (written == simple && resolves(&self.types, simple, owner))
                }
                None => {
                    self.statics.contains(&format!("{owner}.{method}"))
                        || self.statics.contains(&format!("{owner}.*"))
                }
            }
        })
    }
}

/// The method name of a call expression.
fn called(expression: &SyntaxNode) -> Option<String> {
    let call = expression.children.last().filter(|last| last.kind == METHOD_CALL)?;
    call.child("identifier").map(text)
}

/// The expression before the dot of a call or a member access.
fn receiver(expression: &SyntaxNode) -> Option<&SyntaxNode> {
    match expression.children.as_slice() {
        [receiver, dot, _] if receiver.kind == EXPRESSION && text(dot) == "." => Some(receiver),
        _ => None,
    }
}
