//! The text a file's facts are kept as between runs (#1286): the fields the facts of a Rust file
//! use, and nothing else. A fact the text cannot hold is not stored, so the file's facts are worked
//! out again next time: [`encode`] checks that [`decode`] gives back what it was given.
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::sync::Arc;
use ward_analysis_api::domain::types::{CallTarget, ConstantValue, FieldRef, MoreFacts, Resolved, SpanFacts, TypeMembers, TypeRef};

/// Where the flag of a primitive type sits in the stored form of a type: after the name, the arguments and the array depth.
const PRIMITIVE_AT: usize = 3;

const RESOLVED: [(Resolved, &str); 3] = [(Resolved::UnusedImport, "unused_import"), (Resolved::UnusedItem, "unused_item"), (Resolved::CloneOnCopy, "clone_on_copy")];

/// The text of `answer`, or none when it holds a fact that the text does not keep.
pub(super) fn encode(answer: &BTreeMap<String, SpanFacts>) -> Option<String> {
    let text = Value::Object(answer.iter().map(|(key, facts)| (key.clone(), span(facts))).collect()).to_string();
    (decode(&text).as_ref() == Some(answer)).then_some(text)
}

/// The facts `text` holds, or none when it is not the text of [`encode`].
pub(super) fn decode(text: &str) -> Option<BTreeMap<String, SpanFacts>> {
    let Value::Object(spans) = serde_json::from_str(text).ok()? else { return None };
    spans.iter().map(|(key, facts)| Some((key.clone(), read_span(facts)?))).collect()
}

fn span(facts: &SpanFacts) -> Value {
    json!({
        "t": facts.ty.as_ref().map(type_ref),
        "c": facts.call.as_deref().map(call),
        "a": facts.annotations,
        "r": facts.more.resolved.iter().filter_map(|resolved| RESOLVED.iter().find(|(known, _)| known == resolved).map(|(_, name)| name)).collect::<Vec<_>>(),
        "m": facts.members.as_ref().map(|members| members.fields.iter().map(field).collect::<Vec<_>>()),
        "k": facts.constant.as_ref().and_then(number),
    })
}

/// A constant number: an integer or a float, which JSON keeps apart. A text or a boolean is not
/// a fact of a Rust file.
fn number(constant: &ConstantValue) -> Option<Value> {
    match constant {
        ConstantValue::Long(amount) => Some(json!(amount)),
        ConstantValue::Double(amount) => Some(json!(amount)),
        ConstantValue::Text(_) | ConstantValue::Bool(_) => None,
    }
}

fn read_number(value: &Value) -> Option<ConstantValue> {
    match value.as_i64() {
        Some(amount) => Some(ConstantValue::Long(amount)),
        None => value.as_f64().map(ConstantValue::Double),
    }
}

fn type_ref(ty: &TypeRef) -> Value {
    json!([ty.name, ty.arguments.iter().map(type_ref).collect::<Vec<_>>(), ty.array_depth, ty.primitive])
}

fn call(target: &CallTarget) -> Value {
    json!({
        "d": target.declaring_type.as_ref().map(type_ref),
        "n": target.name,
        "p": target.parameters.iter().map(type_ref).collect::<Vec<_>>(),
        "r": target.return_type.as_ref().map(type_ref),
        "s": target.is_static,
        "a": target.annotations,
    })
}

fn field(field: &FieldRef) -> Value {
    json!({ "n": field.name, "t": field.ty.as_ref().map(type_ref), "a": field.annotations })
}

fn read_resolved(value: &Value) -> Option<Vec<Resolved>> {
    value.as_array()?.iter().map(|name| RESOLVED.iter().find(|(_, known)| name.as_str() == Some(*known)).map(|(resolved, _)| *resolved)).collect()
}

fn read_span(value: &Value) -> Option<SpanFacts> {
    Some(SpanFacts {
        ty: read_optional(value.get("t")?, read_type).ok()?,
        call: read_optional(value.get("c")?, read_call).ok()?.map(Box::new),
        annotations: read_texts(value.get("a")?)?,
        more: MoreFacts { resolved: read_resolved(value.get("r")?)?, ..MoreFacts::default() }.into(),
        members: read_optional(value.get("m")?, |fields| {
            let fields = fields.as_array()?.iter().map(read_field).collect::<Option<_>>()?;
            Some(Arc::new(TypeMembers { fields, ..TypeMembers::default() }))
        })
        .ok()?,
        constant: read_optional(value.get("k")?, read_number).ok()?,
        ..SpanFacts::default()
    })
}

/// A value that is not what [`encode`] writes.
struct Unreadable;

/// None for null, the value `read` gives for another value it understands, else [`Unreadable`].
fn read_optional<T>(value: &Value, read: impl FnOnce(&Value) -> Option<T>) -> Result<Option<T>, Unreadable> {
    if value.is_null() { Ok(None) } else { read(value).map(Some).ok_or(Unreadable) }
}

fn read_texts(value: &Value) -> Option<Vec<String>> {
    value.as_array()?.iter().map(|text| text.as_str().map(str::to_owned)).collect()
}

fn read_type(value: &Value) -> Option<TypeRef> {
    let parts = value.as_array()?;
    Some(TypeRef {
        name: parts.first()?.as_str()?.to_owned(),
        arguments: read_types(parts.get(1)?)?,
        array_depth: usize::try_from(parts.get(2)?.as_u64()?).ok()?,
        primitive: parts.get(PRIMITIVE_AT)?.as_bool()?,
    })
}

fn read_types(value: &Value) -> Option<Vec<TypeRef>> {
    value.as_array()?.iter().map(read_type).collect()
}

fn read_call(value: &Value) -> Option<CallTarget> {
    Some(CallTarget {
        declaring_type: read_optional(value.get("d")?, read_type).ok()?,
        name: value.get("n")?.as_str()?.to_owned(),
        parameters: read_types(value.get("p")?)?,
        return_type: read_optional(value.get("r")?, read_type).ok()?,
        is_static: value.get("s")?.as_bool()?,
        annotations: read_texts(value.get("a")?)?,
        ..CallTarget::default()
    })
}

fn read_field(value: &Value) -> Option<FieldRef> {
    Some(FieldRef { name: value.get("n")?.as_str()?.to_owned(), ty: read_optional(value.get("t")?, read_type).ok()?, annotations: read_texts(value.get("a")?)?, ..FieldRef::default() })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn named(name: &str) -> TypeRef {
        TypeRef { name: name.to_owned(), arguments: vec![TypeRef::of("u8").expect("type")], array_depth: 1, primitive: false }
    }

    #[test]
    fn what_the_facts_of_a_file_hold_comes_back_as_it_was() {
        let call = CallTarget { declaring_type: Some(named("a::B")), name: "run".to_owned(), parameters: vec![named("c")], return_type: Some(named("d")), is_static: true, annotations: vec!["async".to_owned()], ..CallTarget::default() };
        let members = TypeMembers { fields: vec![FieldRef { name: "x".to_owned(), ty: Some(named("e")), annotations: vec!["pub".to_owned()], ..FieldRef::default() }], ..TypeMembers::default() };
        let facts = SpanFacts { ty: Some(named("f")), call: Some(Box::new(call)), annotations: vec!["note".to_owned()], more: MoreFacts { resolved: vec![Resolved::UnusedItem, Resolved::CloneOnCopy], ..MoreFacts::default() }.into(), members: Some(Arc::new(members)), constant: Some(ConstantValue::Long(-3)), ..SpanFacts::default() };
        let answer = BTreeMap::from([("1:1-1:2".to_owned(), facts), ("2:1".to_owned(), SpanFacts::default()), ("3:1".to_owned(), SpanFacts { constant: Some(ConstantValue::Double(2.0)), ..SpanFacts::default() })]);
        let text = encode(&answer).expect("text");
        assert_eq!(decode(&text), Some(answer));
    }

    #[test]
    fn a_fact_the_text_does_not_keep_is_not_stored() {
        let facts = SpanFacts { more: MoreFacts { hidden_cast: true, ..MoreFacts::default() }.into(), ..SpanFacts::default() };
        assert_eq!(encode(&BTreeMap::from([("1:1".to_owned(), facts)])), None);
        assert_eq!(decode("not json"), None);
        assert_eq!(decode("{\"1:1\":{}}"), None);
    }
}
