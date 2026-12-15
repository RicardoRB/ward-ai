//! The references, messages, pointers and bundled schemas around the validator.
use ward_lang_openapi::domain::document::{DocNode, parse_doc_node};
use ward_lang_openapi::domain::schema::{
    BundledSchemas, Dialect, DocumentSchemaMessages, JsonSchemaValidator, NoReferences, Pointers,
    SchemaMessages,
};

fn node(text: &str) -> DocNode {
    let document = format!("openapi: 3.0.3\nx: {text}\n");
    parse_doc_node("a.yaml", &document)
        .expect("valid yaml")
        .get("x")
        .expect("x")
        .clone()
}

fn texts(messages: Vec<ward_lang_openapi::domain::schema::Message>) -> Vec<String> {
    messages.into_iter().map(|message| message.text).collect()
}

#[test]
fn a_reference_is_followed_or_fails() {
    let root = parse_doc_node(
        "a.yaml",
        "openapi: 3.0.3\ny: {type: string}\nx: {$ref: '#/y'}\n",
    )
    .expect("valid yaml");
    let schema = root.get("x").expect("x").clone();
    let follow = |holder: &DocNode| {
        let reference = holder.string("$ref")?;
        Pointers::at(&root, reference.strip_prefix('#')?)
    };
    let found = JsonSchemaValidator::new(Dialect::Draft4, false, &follow)
        .validate(&schema, &node("1"))
        .expect("resolved");
    assert_eq!(found.len(), 1);
    let failure = JsonSchemaValidator::new(Dialect::Draft4, false, &NoReferences)
        .validate(&schema, &node("1"))
        .expect_err("unresolved");
    assert_eq!(failure.to_string(), "can't resolve reference #/y");
}

#[test]
fn messages_are_worded_like_spectral() {
    let data = node("{id: x, color: gren, tags: [1], extra: 1}");
    let schema = node(
        "{type: object, required: [name], additionalProperties: false, properties: {id: {type: integer}, color: {enum: [green, red]}, tags: {type: array, items: {type: string}}}}",
    );
    let errors = JsonSchemaValidator::new(Dialect::Draft4, true, &NoReferences)
        .validate(&schema, &data)
        .expect("no references");
    let words = texts(SchemaMessages::format(&errors, &data, &["example".to_owned()]));
    for expected in [
        "\"example\" property must have required property \"name\"",
        "Property \"extra\" is not expected to be here",
        "\"id\" property type must be integer",
        "Item at index 0 must be string",
    ] {
        assert!(words.iter().any(|word| word == expected), "{expected}: {words:?}");
    }

    let color = node("{color: gren}");
    let errors = JsonSchemaValidator::new(Dialect::Draft4, true, &NoReferences)
        .validate(&node("{properties: {color: {enum: [green, red]}}}"), &color)
        .expect("no references");
    assert_eq!(
        texts(SchemaMessages::format(&errors, &color, &["example".to_owned()]))[0],
        "\"color\" property must be equal to one of the allowed values: \"green\", \"red\". Did you mean \"green\"?"
    );

    let scalar = node("5");
    let errors = JsonSchemaValidator::new(Dialect::Draft4, false, &NoReferences)
        .validate(&node("{type: string}"), &scalar)
        .expect("no references");
    assert_eq!(
        texts(SchemaMessages::format(&errors, &scalar, &[]))[0],
        "Value type must be string"
    );

    let union = node("true");
    let errors = JsonSchemaValidator::new(Dialect::Draft4, false, &NoReferences)
        .validate(&node("{oneOf: [{type: string}, {type: integer}]}"), &union)
        .expect("no references");
    let words = texts(SchemaMessages::format(&errors, &union, &["example".to_owned()]));
    assert!(words.contains(
        &"\"example\" property must match exactly one schema in oneOf. None of the schemas matched, see the other errors reported for this value".to_owned()
    ));
}

#[test]
fn document_messages_are_worded_without_grouping() {
    let data = node("{color: gren, extra: 1}");
    let schema = node(
        "{properties: {color: {enum: [green, red]}}, additionalProperties: false}",
    );
    let errors = JsonSchemaValidator::new(Dialect::Draft4, true, &NoReferences)
        .validate(&schema, &data)
        .expect("no references");
    let messages = DocumentSchemaMessages::format(&errors, &data);
    let words: Vec<&str> = messages.iter().map(|message| message.text.as_str()).collect();
    assert_eq!(
        words,
        [
            "Property \"extra\" is not expected to be here",
            "\"color\" property must be equal to one of the allowed values: \"green\", \"red\". Did you mean \"green\"?"
        ]
    );
    assert_eq!(messages[0].path, ["extra"]);
    assert_eq!(messages[1].path, ["color"]);
}

#[test]
fn pointers_read_nested_values() {
    let data = node("{a: [{b: 1}]}");
    assert!(Pointers::at(&data, "/a/0/b").is_some());
    assert!(Pointers::at(&data, "").is_some());
    assert!(Pointers::at(&data, "/a/3").is_none());
}

#[test]
fn bundled_schemas_are_found_and_followed() {
    let resolver = BundledSchemas::resolver();
    let schema = BundledSchemas::oas30().expect("the bundled OAS 3.0 schema");
    let valid = parse_doc_node(
        "doc.yaml",
        "openapi: 3.0.3\ninfo: {title: t, version: '1'}\npaths: {}\n",
    )
    .expect("valid yaml");
    let errors = JsonSchemaValidator::new(Dialect::Draft4, true, &resolver)
        .validate(&schema, &valid)
        .expect("resolved");
    assert!(errors.is_empty(), "{errors:?}");

    let invalid = parse_doc_node("doc.yaml", "openapi: 3.0.3\ninfo: {title: t}\npaths: {}\n")
        .expect("valid yaml");
    let errors = JsonSchemaValidator::new(Dialect::Draft4, true, &resolver)
        .validate(&schema, &invalid)
        .expect("resolved");
    assert!(!errors.is_empty());

    let meta = BundledSchemas::json_schema_2020().expect("the bundled meta-schema");
    let errors = JsonSchemaValidator::new(Dialect::Draft2020, true, &resolver)
        .validate(&meta, &node("{type: 5}"))
        .expect("resolved");
    assert!(!errors.is_empty());
    let draft4 = BundledSchemas::json_schema_draft4().expect("the bundled draft 4 schema");
    let errors = JsonSchemaValidator::new(Dialect::Draft4, true, &resolver)
        .validate(&draft4, &node("{type: string}"))
        .expect("resolved");
    assert!(errors.is_empty(), "{errors:?}");
    assert!(!BundledSchemas::oas31().expect("the bundled OAS 3.1 schema").entries.is_empty());
}

#[test]
fn an_openapi_31_document_follows_dynamic_references() {
    let resolver = BundledSchemas::resolver();
    let document = parse_doc_node(
        "doc.yaml",
        "openapi: 3.1.0\ninfo: {title: t, version: '1'}\npaths: {}\ncomponents:\n  schemas:\n    A: {type: 5}\n",
    )
    .expect("valid yaml");
    let errors = JsonSchemaValidator::new(Dialect::Draft2020, true, &resolver)
        .validate(&BundledSchemas::oas31().expect("the bundled OAS 3.1 schema"), &document)
        .expect("resolved");
    assert!(!errors.is_empty());
}
