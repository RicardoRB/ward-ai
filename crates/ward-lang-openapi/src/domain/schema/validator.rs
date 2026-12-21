//! The validator: ajv's keyword order, messages and first-failure behaviour.
use super::error::SchemaError;
use super::json_values;
use super::{combinators, error_messages, keywords, types};
use crate::domain::document::{DocNode, Kind};
use std::collections::HashSet;
use std::fmt;

/// The JSON Schema dialects the validator reads.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Dialect {
    /// Draft 4, where a `$ref` replaces its siblings and `nullable` is read.
    Draft4,
    /// Draft 2020-12, where a `$ref` has siblings.
    Draft2020,
}

/// Which properties a `required` list may leave out because of how the value is used.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Relax {
    /// Every required property is required.
    None,
    /// A request: a `readOnly` property is not required.
    ReadOnly,
    /// A response: a `writeOnly` property is not required.
    WriteOnly,
}

/// Finds the schema a `$ref` object points at.
pub trait RefResolver {
    /// The target of the reference held by `holder`, or none when there is none.
    fn resolve(&self, holder: &DocNode) -> Option<DocNode>;

    /// The schema a `$dynamicRef` to `anchor` reaches: the outermost resource of the dynamic
    /// `scope` (the files of the schemas being checked, outermost first) that declares the
    /// `$dynamicAnchor`.
    fn dynamic(&self, _anchor: &str, _scope: &[String]) -> Option<DocNode> {
        None
    }
}

impl<F> RefResolver for F
where
    F: Fn(&DocNode) -> Option<DocNode>,
{
    fn resolve(&self, holder: &DocNode) -> Option<DocNode> {
        self(holder)
    }
}

/// A resolver that finds nothing: every `$ref` fails.
#[derive(Debug, Clone, Copy, Default)]
pub struct NoReferences;

impl RefResolver for NoReferences {
    fn resolve(&self, _holder: &DocNode) -> Option<DocNode> {
        None
    }
}

/// A reference that points nowhere.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnresolvedReference {
    /// The reference text.
    pub reference: String,
}

impl fmt::Display for UnresolvedReference {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "can't resolve reference {}", self.reference)
    }
}

impl std::error::Error for UnresolvedReference {}

/// A JSON Schema validator over the nodes of a document, with the errors of ajv 8.
///
/// It reports the errors the way ajv 8 does: the same keyword order, the same messages, and, unless `all_errors` is set, only the
/// first failing keyword of each schema. It reads draft 4 (the schemas of OpenAPI 3.0) and draft
/// 2020-12 (OpenAPI 3.1).
///
/// An instance validates one value at a time.
pub struct JsonSchemaValidator<'a> {
    pub(super) dialect: Dialect,
    pub(super) all_errors: bool,
    refs: &'a dyn RefResolver,
    pub(super) errors: Vec<SchemaError>,
    pub(super) relax: Relax,
    pub(super) not_depth: usize,
    pub(super) formats: bool,
    scope: Vec<String>,
    failure: Option<UnresolvedReference>,
}

impl<'a> JsonSchemaValidator<'a> {
    /// Creates a validator; `all_errors` reports every failing keyword rather than the first of
    /// each schema, and `refs` follows a `$ref`.
    #[must_use]
    pub fn new(dialect: Dialect, all_errors: bool, refs: &'a dyn RefResolver) -> Self {
        Self {
            dialect,
            all_errors,
            refs,
            errors: Vec::new(),
            relax: Relax::None,
            not_depth: 0,
            formats: true,
            scope: Vec::new(),
            failure: None,
        }
    }

    /// Makes `format` an annotation that is not checked.
    #[must_use]
    pub fn without_formats(mut self) -> Self {
        self.formats = false;
        self
    }

    /// Sets which properties `required` may leave out.
    #[must_use]
    pub fn relaxing(mut self, mode: Relax) -> Self {
        self.relax = mode;
        self
    }

    /// Validates `data` against `schema`.
    ///
    /// # Errors
    /// Fails when a `$ref` of the schema points nowhere.
    pub fn validate(
        &mut self,
        schema: &DocNode,
        data: &DocNode,
    ) -> Result<Vec<SchemaError>, UnresolvedReference> {
        self.errors.clear();
        self.failure = None;
        self.scope.clear();
        self.check(schema, data, "", &mut HashSet::new());
        match self.failure.take() {
            Some(failure) => Err(failure),
            None => Ok(std::mem::take(&mut self.errors)),
        }
    }

    /// Validates one value; `evaluated` collects the names of the properties a schema read.
    pub(super) fn check(
        &mut self,
        schema: &DocNode,
        data: &DocNode,
        path: &str,
        evaluated: &mut HashSet<String>,
    ) -> bool {
        if self.failure.is_some() {
            return false;
        }
        if schema.kind == Kind::Boolean {
            return self.boolean_schema(schema, path);
        }
        if schema.kind != Kind::Object {
            return true;
        }
        let reference = schema.get("$ref").filter(|node| node.kind == Kind::String);
        if let (Some(reference), Dialect::Draft4) = (reference, self.dialect) {
            return match self.target(schema, reference) {
                Some(target) => self.check(&target, data, path, evaluated),
                None => false,
            };
        }
        let before = self.errors.len();
        let entered = self.scope.last().is_none_or(|last| *last != schema.file);
        if entered {
            self.scope.push(schema.file.clone());
        }
        let valid = self.keywords(schema, reference, data, path, evaluated);
        if self.all_errors {
            error_messages::apply(self, schema, path, before);
        }
        if entered {
            self.scope.pop();
        }
        valid
    }

    fn keywords(
        &mut self,
        schema: &DocNode,
        reference: Option<&DocNode>,
        data: &DocNode,
        path: &str,
        evaluated: &mut HashSet<String>,
    ) -> bool {
        chain!(
            self,
            types::check(self, schema, data, path),
            self.follow(schema, reference, data, path, evaluated),
            self.dynamic_ref(schema, data, path, evaluated),
            combinators::check(self, schema, data, path, evaluated),
            keywords::check(self, schema, data, path, evaluated)
        )
    }

    fn boolean_schema(&mut self, schema: &DocNode, path: &str) -> bool {
        if json_values::is_true(Some(schema)) {
            return true;
        }
        self.errors.push(SchemaError::of(
            "false schema",
            path,
            "boolean schema is false",
        ));
        false
    }

    /// Whether the value is checked inside a `not`.
    pub(super) fn is_inside_not(&self) -> bool {
        self.not_depth > 0
    }
}

/// Following references.
impl<'a> JsonSchemaValidator<'a> {
    fn follow(
        &mut self,
        schema: &DocNode,
        reference: Option<&DocNode>,
        data: &DocNode,
        path: &str,
        evaluated: &mut HashSet<String>,
    ) -> bool {
        let Some(reference) = reference else {
            return true;
        };
        match self.target(schema, reference) {
            Some(target) => self.check(&target, data, path, evaluated),
            None => false,
        }
    }

    fn dynamic_ref(
        &mut self,
        schema: &DocNode,
        data: &DocNode,
        path: &str,
        evaluated: &mut HashSet<String>,
    ) -> bool {
        let reference = schema
            .get("$dynamicRef")
            .filter(|node| node.text.starts_with('#'));
        let (Some(reference), Dialect::Draft2020) = (reference, self.dialect) else {
            return true;
        };
        match self.refs.dynamic(&reference.text[1..], &self.scope) {
            Some(target) => self.check(&target, data, path, evaluated),
            None => self.unresolved(&reference.text),
        }
    }

    fn target(&mut self, holder: &DocNode, reference: &DocNode) -> Option<DocNode> {
        let target = self.refs.resolve(holder);
        if target.is_none() {
            self.unresolved(&reference.text);
        }
        target
    }

    /// Records the first reference that points nowhere; always false.
    fn unresolved(&mut self, reference: &str) -> bool {
        if self.failure.is_none() {
            self.failure = Some(UnresolvedReference {
                reference: reference.to_owned(),
            });
        }
        false
    }
}
