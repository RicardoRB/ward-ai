//! The JSON Schema validator reports the errors the way ajv does.
use ward_lang_openapi::domain::document::{DocNode, parse_doc_node};
use ward_lang_openapi::domain::schema::{Dialect, JsonSchemaValidator, NoReferences, Relax};

fn node(text: &str) -> DocNode {
    let document = format!("openapi: 3.0.3\nx: {text}\n");
    parse_doc_node("a.yaml", &document)
        .expect("valid yaml")
        .get("x")
        .expect("x")
        .clone()
}

fn messages(dialect: Dialect, all: bool, schema: &str, data: &str) -> Vec<String> {
    JsonSchemaValidator::new(dialect, all, &NoReferences)
        .validate(&node(schema), &node(data))
        .expect("no references")
        .into_iter()
        .map(|error| error.message)
        .collect()
}

fn draft4(schema: &str, data: &str) -> Vec<String> {
    messages(Dialect::Draft4, false, schema, data)
}

fn none() -> Vec<String> {
    Vec::new()
}

#[test]
fn types_and_nullable_are_checked() {
    assert_eq!(draft4("{type: string}", "1"), ["must be string"]);
    assert_eq!(
        draft4("{type: [string, integer]}", "true"),
        ["must be string,integer"]
    );
    assert_eq!(draft4("{type: string, nullable: true}", "null"), none());
    assert_eq!(
        draft4("{type: string, nullable: true}", "1"),
        ["must be string,null"]
    );
    assert_eq!(draft4("{type: integer}", "1.0"), none());
    assert_eq!(draft4("{type: number}", "1.5"), none());
    assert_eq!(draft4("{type: boolean}", "true"), none());
    assert_eq!(draft4("{type: array}", "[]"), none());
    assert_eq!(draft4("{type: object}", "{}"), none());
    assert_eq!(draft4("{type: bogus}", "{}"), ["must be bogus"]);
}

#[test]
fn numbers_and_strings_are_checked() {
    assert_eq!(draft4("{minimum: 5}", "1"), ["must be >= 5"]);
    assert_eq!(
        draft4("{maximum: 5, exclusiveMaximum: true}", "5"),
        ["must be < 5"]
    );
    assert_eq!(
        draft4("{minimum: 5, exclusiveMinimum: true}", "5"),
        ["must be > 5"]
    );
    assert_eq!(draft4("{maximum: 5}", "6"), ["must be <= 5"]);
    assert_eq!(draft4("{multipleOf: 3}", "4"), ["must be multiple of 3"]);
    assert_eq!(draft4("{multipleOf: 3}", "6"), none());
    assert_eq!(
        draft4("{minLength: 3}", "ab"),
        ["must NOT have fewer than 3 characters"]
    );
    assert_eq!(
        draft4("{maxLength: 1}", "ab"),
        ["must NOT have more than 1 characters"]
    );
    assert_eq!(
        draft4("{pattern: '^a'}", "b"),
        ["must match pattern \"^a\""]
    );
    assert_eq!(draft4("{pattern: '('}", "b"), none());
}

#[test]
fn formats_are_checked() {
    assert_eq!(
        draft4("{format: uuid}", "x"),
        ["must match format \"uuid\""]
    );
    assert_eq!(draft4("{format: unknown}", "x"), none());
    for (format, value) in [
        ("date", "2020-02-30"),
        ("time", "10:00:00"),
        ("date-time", "2020-01-01T10:00:00"),
        ("uri", "nope"),
        ("uri-reference", "a b"),
        ("email", "x"),
        ("hostname", "a b"),
        ("ipv4", "300.1.1.1"),
        ("ipv6", "zz"),
        ("byte", "***"),
        ("json-pointer", "a"),
        ("regex", "("),
    ] {
        let found = draft4(&format!("{{format: {format}}}"), &format!("\"{value}\""));
        assert_eq!(found.len(), 1, "{format}");
    }
    assert_eq!(draft4("{format: date}", "2020-02-29"), none());
    assert_eq!(
        draft4("{format: date-time}", "2020-01-01T10:00:00Z"),
        none()
    );
    assert_eq!(draft4("{format: uri}", "https://a.example/b?c#d"), none());
    assert_eq!(draft4("{format: email}", "a@b.example"), none());
    assert_eq!(draft4("{format: ipv6}", "::1"), none());
}

#[test]
fn formats_can_be_left_unchecked() {
    let schema = node("{format: uuid}");
    let data = node("x");
    let found = JsonSchemaValidator::new(Dialect::Draft4, false, &NoReferences)
        .without_formats()
        .validate(&schema, &data)
        .expect("no references");
    assert!(found.is_empty());
}

#[test]
fn arrays_and_objects_are_checked() {
    assert_eq!(
        draft4("{minItems: 2}", "[1]"),
        ["must NOT have fewer than 2 items"]
    );
    assert_eq!(
        draft4("{maxItems: 1}", "[1, 2]"),
        ["must NOT have more than 1 items"]
    );
    assert_eq!(
        draft4("{uniqueItems: true}", "[1, 2, 1]"),
        ["must NOT have duplicate items (items ## 0 and 2 are identical)"]
    );
    assert_eq!(
        draft4("{uniqueItems: true, items: {type: string}}", "[a, b, a]"),
        ["must NOT have duplicate items (items ## 2 and 0 are identical)"]
    );
    assert_eq!(
        draft4("{items: {type: string}}", "[a, 1]"),
        ["must be string"]
    );
    assert_eq!(
        draft4(
            "{items: [{type: string}, {type: integer}], additionalItems: {type: boolean}}",
            "[a, 1, 2]"
        ),
        ["must be boolean"]
    );
    assert_eq!(
        draft4("{minProperties: 2}", "{a: 1}"),
        ["must NOT have fewer than 2 properties"]
    );
    assert_eq!(
        draft4("{maxProperties: 1}", "{a: 1, b: 2}"),
        ["must NOT have more than 1 properties"]
    );
    assert_eq!(
        draft4("{required: [a]}", "{}"),
        ["must have required property 'a'"]
    );
    assert_eq!(
        draft4(
            "{properties: {a: {type: string}}, additionalProperties: false}",
            "{a: 1, b: 2}"
        ),
        ["must NOT have additional properties"]
    );
    assert_eq!(
        draft4("{additionalProperties: {type: integer}}", "{a: x}"),
        ["must be integer"]
    );
    assert_eq!(
        draft4(
            "{patternProperties: {'^x-': {type: string}}, additionalProperties: false}",
            "{x-a: 1}"
        ),
        ["must be string"]
    );
}

#[test]
fn combinators_are_checked() {
    assert_eq!(draft4("{const: 1}", "2"), ["must be equal to constant"]);
    assert_eq!(
        draft4("{enum: [a, b]}", "c"),
        ["must be equal to one of the allowed values"]
    );
    assert_eq!(
        draft4("{not: {type: string}}", "x"),
        ["must NOT be valid"]
    );
    assert_eq!(
        draft4("{anyOf: [{type: string}, {type: integer}]}", "true"),
        ["must be string", "must be integer", "must match a schema in anyOf"]
    );
    assert_eq!(
        draft4("{oneOf: [{type: string}, {type: string}]}", "a"),
        ["must match exactly one schema in oneOf"]
    );
    assert_eq!(
        draft4("{oneOf: [{type: string}, {type: integer}]}", "1"),
        none()
    );
    assert_eq!(
        draft4("{allOf: [{required: [a]}, {required: [b]}]}", "{}"),
        ["must have required property 'a'"]
    );
    assert_eq!(
        messages(
            Dialect::Draft4,
            true,
            "{allOf: [{required: [a]}, {required: [b]}]}",
            "{}"
        ),
        [
            "must have required property 'a'",
            "must have required property 'b'"
        ]
    );
    let conditional = "{if: {required: [t]}, then: {required: [y]}, else: {required: [z]}}";
    assert_eq!(
        messages(Dialect::Draft2020, false, conditional, "{t: 1}"),
        [
            "must have required property 'y'",
            "must match \"then\" schema"
        ]
    );
    assert_eq!(
        messages(Dialect::Draft2020, false, conditional, "{}"),
        [
            "must have required property 'z'",
            "must match \"else\" schema"
        ]
    );
}

#[test]
fn draft2020_reads_tuples_bounds_and_unevaluated_properties() {
    let check = |schema: &str, data: &str| messages(Dialect::Draft2020, false, schema, data);
    assert_eq!(
        check("{prefixItems: [{type: string}], items: {type: boolean}}", "[1, x]"),
        ["must be string"]
    );
    assert_eq!(
        check("{exclusiveMinimum: 5, exclusiveMaximum: 6}", "5"),
        ["must be > 5"]
    );
    assert_eq!(check("{exclusiveMaximum: 6}", "6"), ["must be < 6"]);
    assert_eq!(
        check(
            "{properties: {a: {}}, unevaluatedProperties: false}",
            "{a: 1, b: 2}"
        ),
        ["must NOT have unevaluated properties"]
    );
    assert_eq!(
        check("{unevaluatedProperties: {type: integer}}", "{b: x}"),
        ["must be integer"]
    );
    assert_eq!(check("false", "1"), ["boolean schema is false"]);
    assert_eq!(check("true", "1"), none());
}

#[test]
fn read_only_and_write_only_properties_can_be_left_out() {
    let schema = node("{required: [a, b], properties: {a: {readOnly: true}, b: {writeOnly: true}}}");
    let data = node("{}");
    let details = |relax| {
        JsonSchemaValidator::new(Dialect::Draft4, true, &NoReferences)
            .relaxing(relax)
            .validate(&schema, &data)
            .expect("no references")
            .into_iter()
            .map(|error| error.detail)
            .collect::<Vec<_>>()
    };
    assert_eq!(details(Relax::ReadOnly), ["b"]);
    assert_eq!(details(Relax::WriteOnly), ["a"]);
}

#[test]
fn dependencies_and_property_names_are_checked() {
    assert_eq!(
        draft4("{dependencies: {a: [b, c]}}", "{a: 1}"),
        ["must have properties b, c when property a is present"]
    );
    assert_eq!(
        draft4("{dependencies: {a: [b]}}", "{a: 1}"),
        ["must have property b when property a is present"]
    );
    let check = |schema: &str, data: &str| messages(Dialect::Draft2020, false, schema, data);
    assert_eq!(
        check("{dependentRequired: {a: [b]}}", "{a: 1}"),
        ["must have property b when property a is present"]
    );
    assert_eq!(
        check("{dependentSchemas: {a: {required: [b]}}}", "{a: 1}"),
        ["must have required property 'b'"]
    );
    assert_eq!(
        check("{propertyNames: {pattern: '^x'}}", "{xa: 1, b: 2}"),
        ["must match pattern \"^x\"", "property name 'b' is invalid"]
    );
}

#[test]
fn error_message_replaces_the_errors_of_a_schema() {
    let found = messages(
        Dialect::Draft2020,
        true,
        "{type: string, errorMessage: 'bad value'}",
        "1",
    );
    assert_eq!(found, ["bad value"]);
}
