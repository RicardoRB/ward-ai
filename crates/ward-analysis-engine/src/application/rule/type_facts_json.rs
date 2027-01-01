//! Reads the `types.json` of a rule fixture: the fact objects of the resolver protocol, keyed by
//! `line:column` or `line:column-line:column`, so type-aware rules are tested without a resolver.
//! A fact left out is unknown; a field of the wrong shape rejects the whole file.
use serde_json::{Map, Value};
use std::collections::BTreeMap;
use std::sync::Arc;
use ward_analysis_api::domain::ir::{SourceUnit, Span, SyntaxNode};
use ward_analysis_api::domain::port::TypeFacts;
use ward_analysis_api::domain::types::{
    Accessibility, BodyFacts, CallTarget, ConstantValue, FactKind, FieldRef, MoreFacts, ParameterModifier, SpanFacts, TypeComponent, TypeKind, TypeMembers,
    TypeRef, TypeShape, UnitTypeFacts,
};

type Parsed<T> = Result<T, String>;

/// Facts that come from a fixture, the same for every unit and span.
#[derive(Debug, Clone, Default)]
pub struct FixtureTypeFacts(Arc<UnitTypeFacts>);

impl FixtureTypeFacts {
    /// The facts `json` holds.
    ///
    /// # Errors
    /// Fails when `json` is not well-formed facts.
    pub fn parse(json: &str) -> Parsed<Self> {
        parse_type_facts(json).map(|facts| Self(Arc::new(facts)))
    }
}

impl TypeFacts for FixtureTypeFacts {
    fn facts_in(
        &self,
        _unit: &SourceUnit,
        _: Option<&SyntaxNode>,
        _spans: &[Span],
        _kinds: &std::collections::BTreeSet<FactKind>,
    ) -> Arc<UnitTypeFacts> {
        Arc::clone(&self.0)
    }
}

/// The facts of a `types.json`.
///
/// # Errors
/// Fails when the text is not JSON or a fact has the wrong shape.
pub fn parse_type_facts(json: &str) -> Parsed<UnitTypeFacts> {
    let root: Value = serde_json::from_str(json).map_err(|error| error.to_string())?;
    let object = object(&root)?;
    let mut facts = BTreeMap::new();
    for (key, value) in object {
        facts.insert(key.clone(), span_facts(object_of(value)?)?);
    }
    Ok(UnitTypeFacts::new(facts))
}

fn object(value: &Value) -> Parsed<&Map<String, Value>> {
    value
        .as_object()
        .ok_or_else(|| "expected an object".to_owned())
}

fn object_of(value: &Value) -> Parsed<&Map<String, Value>> {
    object(value)
}

fn text(value: Option<&Value>) -> Parsed<String> {
    value
        .and_then(Value::as_str)
        .map(str::to_owned)
        .ok_or_else(|| "expected a string".to_owned())
}

fn strings(value: Option<&Value>) -> Parsed<Vec<String>> {
    list(value)?.iter().map(|item| text(Some(item))).collect()
}

fn list(value: Option<&Value>) -> Parsed<&[Value]> {
    match value {
        None | Some(Value::Null) => Ok(&[]),
        Some(Value::Array(items)) => Ok(items),
        Some(_) => Err("expected a list".to_owned()),
    }
}

fn flag(value: Option<&Value>) -> bool {
    value.and_then(Value::as_bool).unwrap_or(false)
}

fn optional<T>(
    map: &Map<String, Value>,
    key: &str,
    read: impl Fn(&Value) -> Parsed<T>,
) -> Parsed<Option<T>> {
    map.get(key).map(read).transpose()
}

fn many<T>(value: Option<&Value>, read: impl Fn(&Value) -> Parsed<T>) -> Parsed<Vec<T>> {
    list(value)?.iter().map(read).collect()
}

fn span_facts(fact: &Map<String, Value>) -> Parsed<SpanFacts> {
    Ok(SpanFacts {
        ty: optional(fact, "type", type_ref)?,
        shape: optional(fact, "shape", shape)?.map(Box::new),
        call: optional(fact, "call", call)?.map(Box::new),
        annotations: strings(fact.get("annotations"))?,
        constant: fact.get("constant").map(constant).transpose()?,
        members: optional(fact, "members", members)?.map(std::sync::Arc::new),
        more: more_facts(fact)?.into(),
    })
}

/// The facts that few spans have.
fn more_facts(fact: &Map<String, Value>) -> Parsed<MoreFacts> {
    Ok(MoreFacts {
        scopes: strings(fact.get("scopes"))?,
        overrides: many(fact.get("overrides"), call)?,
        thrown: many(fact.get("thrown"), type_ref)?,
        field: optional(fact, "field", field)?,
        function_result: optional(fact, "functionResult", type_ref)?,
        thrown_complete: fact.get("thrownComplete").and_then(Value::as_bool).unwrap_or(false),
        varargs_array_needed: flag(fact.get("varargsArrayNeeded")),
        ..MoreFacts::default()
    })
}

fn constant(value: &Value) -> Parsed<ConstantValue> {
    match value {
        Value::String(text) => Ok(ConstantValue::Text(text.clone())),
        Value::Bool(flag) => Ok(ConstantValue::Bool(*flag)),
        Value::Number(number) => Ok(number.as_i64().map_or_else(
            || ConstantValue::Double(number.as_f64().unwrap_or(0.0)),
            ConstantValue::Long,
        )),
        _ => Err("expected a constant".to_owned()),
    }
}

fn members(value: &Value) -> Parsed<TypeMembers> {
    let members = object(value)?;
    Ok(TypeMembers {
        methods: many(members.get("methods"), call)?.into(),
        unresolved_methods: 0,
        fields: many(members.get("fields"), field)?,
        ancestors: many(members.get("ancestors"), type_ref)?,
        project_ancestors: strings(members.get("projectAncestors"))?,
        unresolved_names: strings(members.get("unresolvedNames"))?,
        ancestor_kinds: strings(members.get("ancestorKinds"))?.iter().map(|name| kind(name)).collect::<Parsed<Vec<_>>>()?,
        base_class: optional(members, "baseClass", type_ref)?,
        annotations: strings(members.get("annotations"))?,
        inherited_methods: many(members.get("inheritedMethods"), call)?.into(),
        inherited_fields: many(members.get("inheritedFields"), field)?,
        annotation_values: values(members.get("annotationValues"))?,
        components: many(members.get("components"), component)?,
        own_data_methods: Vec::new(),
        unreadable_ancestor: flag(members.get("unreadableAncestor")),
        generated_equals: flag(members.get("generatedEquals")),
        co_implemented: strings(members.get("coImplemented"))?,
    })
}

fn component(value: &Value) -> Parsed<TypeComponent> {
    let part = object(value)?;
    Ok(TypeComponent {
        ty: optional(part, "type", type_ref)?,
        shape: optional(part, "shape", shape)?,
        members: optional(part, "members", members)?,
    })
}

/// `{"<annotation>#<element>": [values]}`; a single value may be written bare.
fn values(value: Option<&Value>) -> Parsed<BTreeMap<String, Vec<String>>> {
    let Some(value) = value else {
        return Ok(BTreeMap::new());
    };
    object(value)?
        .iter()
        .map(|(key, item)| {
            let items = match item {
                Value::Array(_) => strings(Some(item))?,
                other => vec![text(Some(other))?],
            };
            Ok((key.clone(), items))
        })
        .collect()
}

fn field(value: &Value) -> Parsed<FieldRef> {
    let field = object(value)?;
    Ok(FieldRef {
        name: text(field.get("name"))?,
        ty: optional(field, "type", type_ref)?,
        is_static: flag(field.get("static")),
        is_final: flag(field.get("final")),
        annotations: strings(field.get("annotations"))?,
        accessibility: optional_accessibility(field)?,
    })
}

fn shape(value: &Value) -> Parsed<TypeShape> {
    let shape = object(value)?;
    Ok(TypeShape {
        kind: kind(&text(shape.get("kind"))?)?,
        is_abstract: flag(shape.get("abstract")),
        is_final: flag(shape.get("final")),
        is_sealed: flag(shape.get("sealed")),
        supertypes: many(shape.get("supertypes"), type_ref)?,
    })
}

fn kind(name: &str) -> Parsed<TypeKind> {
    match name.to_ascii_uppercase().as_str() {
        "CLASS" => Ok(TypeKind::Class),
        "INTERFACE" => Ok(TypeKind::Interface),
        "ENUM" => Ok(TypeKind::Enum),
        "RECORD" => Ok(TypeKind::Record),
        "ANNOTATION" => Ok(TypeKind::Annotation),
        "STRUCT" => Ok(TypeKind::Struct),
        "DELEGATE" => Ok(TypeKind::Delegate),
        other => Err(format!("unknown type kind {other}")),
    }
}

fn call(value: &Value) -> Parsed<CallTarget> {
    let call = object(value)?;
    Ok(CallTarget {
        declaring_type: Some(type_ref(call.get("declaring").ok_or("a call needs a declaring type")?)?),
        name: text(call.get("name"))?,
        parameters: many(call.get("params"), type_ref)?,
        return_type: optional(call, "returns", type_ref)?,
        is_static: flag(call.get("static")),
        is_varargs: flag(call.get("varargs")),
        never_returns: flag(call.get("neverReturns")),
        annotations: strings(call.get("annotations"))?,
        parameter_annotations: many(call.get("paramAnnotations"), |item| {
            strings(Some(item))
        })?,
        declaring_annotations: strings(call.get("declaringAnnotations"))?,
        compatible_with: strings(call.get("compatibleWith"))?,
        type_parameters: strings(call.get("typeParameters"))?,
        declaring_type_parameters: strings(call.get("declaringTypeParameters"))?,
        is_final: call.get("final").map(|item| flag(Some(item))),
        annotation_values: values(call.get("annotationValues"))?,
        declaring_annotation_values: values(call.get("declaringAnnotationValues"))?,
        is_abstract: call.get("abstract").map(|item| flag(Some(item))),
        accessibility: optional_accessibility(call)?,
        is_virtual: call.get("virtual").map(|item| flag(Some(item))),
        is_override: call.get("override").map(|item| flag(Some(item))),
        is_sealed: call.get("sealed").map(|item| flag(Some(item))),
        parameter_modifiers: many(call.get("paramModifiers"), parameter_modifier)?,
        parameter_names: strings(call.get("paramNames"))?,
        overloads: many(call.get("overloads"), |item| many(Some(item), type_ref))?,
        body: BodyFacts {
            declared_by_project: flag(call.get("declaredByProject")),
            same_signature: flag(call.get("sameSignature")),
            ..BodyFacts::default()
        },
    })
}

fn optional_accessibility(object: &Map<String, Value>) -> Parsed<Option<Accessibility>> {
    let Some(value) = object.get("accessibility") else { return Ok(None) };
    match text(Some(value))?.to_ascii_lowercase().as_str() {
        "public" => Ok(Some(Accessibility::Public)),
        "protected" => Ok(Some(Accessibility::Protected)),
        "internal" => Ok(Some(Accessibility::Internal)),
        "protected internal" => Ok(Some(Accessibility::ProtectedInternal)),
        "private protected" => Ok(Some(Accessibility::PrivateProtected)),
        "private" => Ok(Some(Accessibility::Private)),
        other => Err(format!("unknown accessibility {other}")),
    }
}

/// `null` or `""` for a parameter passed by value.
fn parameter_modifier(value: &Value) -> Parsed<Option<ParameterModifier>> {
    if value.is_null() {
        return Ok(None);
    }
    match text(Some(value))?.to_ascii_lowercase().as_str() {
        "" => Ok(None),
        "ref" => Ok(Some(ParameterModifier::Ref)),
        "out" => Ok(Some(ParameterModifier::Out)),
        "in" => Ok(Some(ParameterModifier::In)),
        "params" => Ok(Some(ParameterModifier::Params)),
        other => Err(format!("unknown parameter modifier {other}")),
    }
}

fn type_ref(value: &Value) -> Parsed<TypeRef> {
    let ty = object(value)?;
    let depth = ty.get("array").and_then(Value::as_u64).unwrap_or(0);
    Ok(TypeRef {
        name: text(ty.get("name"))?,
        arguments: many(ty.get("args"), type_ref)?,
        array_depth: usize::try_from(depth).map_err(|error| error.to_string())?,
        primitive: flag(ty.get("primitive")),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn every_accessibility_of_types_json_reads_and_an_unknown_one_is_rejected() {
        let read = |value: Value| optional_accessibility(json!({ "accessibility": value }).as_object().expect("object"));
        let cases = [
            ("public", Accessibility::Public),
            ("Protected", Accessibility::Protected),
            ("internal", Accessibility::Internal),
            ("protected internal", Accessibility::ProtectedInternal),
            ("private protected", Accessibility::PrivateProtected),
            ("private", Accessibility::Private),
        ];
        for (text, expected) in cases {
            assert_eq!(read(json!(text)), Ok(Some(expected)), "{text}");
        }
        assert_eq!(optional_accessibility(&Map::new()), Ok(None));
        assert_eq!(read(json!("friend")), Err("unknown accessibility friend".to_owned()));
    }

    #[test]
    fn every_parameter_modifier_of_types_json_reads_and_an_unknown_one_is_rejected() {
        let cases = [
            (json!(null), None),
            (json!(""), None),
            (json!("ref"), Some(ParameterModifier::Ref)),
            (json!("OUT"), Some(ParameterModifier::Out)),
            (json!("in"), Some(ParameterModifier::In)),
            (json!("params"), Some(ParameterModifier::Params)),
        ];
        for (value, expected) in cases {
            assert_eq!(parameter_modifier(&value), Ok(expected), "{value}");
        }
        assert_eq!(parameter_modifier(&json!("scoped")), Err("unknown parameter modifier scoped".to_owned()));
    }

    #[test]
    fn the_base_class_and_the_ancestor_kinds_of_types_json_read() {
        let found = members(&json!({
            "ancestors": [{"name": "N.Root"}, {"name": "N.IA"}],
            "ancestorKinds": ["class", "INTERFACE"],
            "baseClass": {"name": "N.Root"}
        }))
        .expect("members");
        assert_eq!(found.ancestor_kinds, [TypeKind::Class, TypeKind::Interface]);
        assert_eq!(found.base_class.map(|base| base.name), Some("N.Root".to_owned()));
        assert!(members(&json!({"ancestorKinds": ["union"]})).is_err());
        assert_eq!(members(&json!({})).expect("members").base_class, None);
    }
}
