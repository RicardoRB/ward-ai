//! Where one type qualifier is declared on the methods and fields of a file: the sources a value
//! can come from and the sinks that require a qualifier. A method or field of another file is
//! unknown, so it is neither.

use super::scope::{Method, Qualifier, QualifierScope};
use super::state::{Origin, Source};
use super::when::When;
use crate::domain::checks::nullness::null_flow::events::{NullEvent, Operand};
use crate::domain::checks::nullness::null_flow::scope::key;
use crate::domain::checks::nullness::null_flow::syntax::is_name;
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_api::domain::types::{CallTarget, UnitTypeFacts};
use ward_analysis_engine::domain::check::text;

/// The sources and sinks of one qualifier in one body.
pub(super) struct QualSites<'s> {
    /// The type facts of the file.
    pub types: &'s UnitTypeFacts,
    /// The qualifiers of the file and where it applies them.
    pub scope: &'s QualifierScope,
    /// The qualifier being checked.
    pub qualifier: &'s Qualifier,
    /// The simple name of the type that declares the body.
    pub type_name: String,
    /// What the body declares, if the file declares it unambiguously.
    pub method: Option<&'s Method>,
}

impl QualSites<'_> {
    /// What the callee of `call` requires of argument `index`.
    pub(super) fn parameter_need(&self, call: &NullEvent<'_>, index: usize) -> Option<When> {
        let target = self.types.call_target(&call.node?.span)?;
        let callee = self.declared(target)?;
        callee
            .parameters
            .get(index)?
            .get(&self.qualifier.name)
            .copied()
    }

    /// What the body requires of the value it returns.
    pub(super) fn return_need(&self) -> Option<When> {
        self.method.filter(|method| !method.coerces)?.returns.get(&self.qualifier.name).copied()
    }

    /// What the field requires of the value stored into it.
    pub(super) fn field_need(&self, field: &str) -> Option<When> {
        let declared = self
            .scope
            .fields
            .get(&format!("{}#{field}", self.type_name))?;
        declared.get(&self.qualifier.name).copied()
    }

    /// The source of the value of `operand`, written as `node`, when it is a call or field of the
    /// file.
    pub(super) fn source_of(&self, operand: &Operand, node: Option<&SyntaxNode>) -> Option<Source> {
        let node = node.filter(|_| operand.variable.is_none())?;
        let returned = self
            .types
            .call_target(&node.span)
            .and_then(|target| self.declared(target));
        match returned {
            Some(found) => Some(source(
                Origin::ReturnValue,
                found.returns.get(&self.qualifier.name).copied(),
            )),
            None => self.field(node),
        }
    }

    fn field(&self, node: &SyntaxNode) -> Option<Source> {
        let written = text(node);
        let name = written
            .strip_prefix("this.")
            .filter(|rest| is_name(rest))
            .or_else(|| is_name(&written).then_some(written.as_str()))?;
        let declared = self
            .scope
            .fields
            .get(&format!("{}#{name}", self.type_name))?;
        Some(source(
            Origin::FieldLoad,
            declared.get(&self.qualifier.name).copied(),
        ))
    }

    fn declared(&self, target: &CallTarget) -> Option<&Method> {
        let declaring = target.declaring_type.as_ref()?;
        let key = key(&declaring.name, &target.name, target.parameters.len());
        self.scope.methods.get(&key)
    }

    /// Whether a source is tracked: an unknown value only counts for a strict qualifier.
    pub(super) fn tracked(&self, source: &Source) -> bool {
        source.when != When::Unknown || self.qualifier.strict
    }
}

/// The source a declaration makes: its annotation, or unknown when it has none.
pub(super) fn source(origin: Origin, declared: Option<When>) -> Source {
    Source {
        origin,
        when: declared.unwrap_or(When::Unknown),
        explicit: declared.is_some(),
    }
}
