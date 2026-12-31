use super::{decode, encode};
use ward_analysis_api::domain::types::{DeclaredCallable, DeclaredParameter};
use crate::domain::types::index::digest::sha256;
use crate::domain::types::holds::{Arg, Summary, Value};
use crate::domain::types::index::entry::{FileEntry, PackageInfo, StoredClass};
use crate::domain::types::jtype::JType;
use crate::domain::types::opaque::Declaration;
use crate::domain::types::model::{Arity, JvmClass, JvmField, JvmMethod, Kind, OnlyReturn, RawEquals, TypeParam, Unresolved};
use std::collections::BTreeMap;
use std::sync::Arc;
use ward_analysis_api::domain::types::ConstantValue;

fn types() -> Vec<JType> {
    vec![
        JType::primitive("int"),
        JType::Class { name: "java.util.Map$Entry".to_owned(), args: vec![JType::Var("K".to_owned()), JType::class("ñ.É")] },
        JType::Array(Box::new(JType::Array(Box::new(JType::object())))),
        JType::Wildcard { bound: None, upper: true },
        JType::Wildcard { bound: Some(Box::new(JType::object())), upper: false },
    ]
}

fn values() -> Vec<Value> {
    let arg = |value, ty| Arg { value, ty };
    vec![
        Value::Parameter(70_000),
        Value::Field,
        Value::New { class: "a.B".to_owned(), args: vec![arg(Value::Plain, Some(JType::object()))] },
        Value::Delegate { to_super: true, args: vec![arg(Value::Unknown, None)] },
        Value::Call { name: "of".to_owned(), args: Vec::new() },
        Value::Plain,
        Value::Unknown,
    ]
}

fn field(name: &str, constant: Option<ConstantValue>) -> JvmField {
    JvmField { name: name.to_owned(), access: u16::MAX, ty: JType::object(), constant, annotations: vec!["a.Ann".to_owned()] }
}

fn method(equals: Option<RawEquals>, holds: Option<Summary>) -> JvmMethod {
    JvmMethod {
        name: "m".to_owned(),
        access: 0x2001,
        type_params: vec![TypeParam { name: "T".to_owned(), bounds: types() }],
        params: types(),
        returns: JType::primitive("void"),
        thrown: vec![JType::class("java.io.IOException")],
        annotations: vec!["Deprecated".to_owned(), String::new()],
        param_annotations: vec![Vec::new(), vec!["a.Ann".to_owned()]],
        compatible_with: vec![String::new(), "E".to_owned()],
        annotation_values: BTreeMap::from([("a.Ann#value".to_owned(), vec!["x\ny".to_owned(), "x".to_owned()])]),
        param_names: vec!["first".to_owned()],
        equals,
        holds: holds.map(Arc::new),
    }
}

fn class(kind: Kind) -> JvmClass {
    JvmClass {
        name: "a.B$C".to_owned(),
        kind,
        access: 0x0411,
        superclass: Some(JType::object()),
        interfaces: types(),
        type_params: vec![TypeParam { name: "E".to_owned(), bounds: Vec::new() }],
        fields: vec![
            field("text", Some(ConstantValue::Text("0\n\u{1f600}".to_owned()))),
            field("yes", Some(ConstantValue::Bool(true))),
            field("least", Some(ConstantValue::Long(i64::MIN))),
            field("minus", Some(ConstantValue::Long(-1))),
            field("nan", Some(ConstantValue::Double(f64::from_bits(0x7ff8_0000_0000_0001)))),
            field("negative_zero", Some(ConstantValue::Double(-0.0))),
            field("none", None),
        ],
        methods: vec![
            method(
                Some(RawEquals { only: Some(OnlyReturn::Identity), compares_class: true, requires_super: false, accepts: vec!["B".to_owned()], accessors: vec!["a".to_owned()] }),
                Some(Summary::Returns(values())),
            ),
            method(Some(RawEquals { only: Some(OnlyReturn::AsksSuper), ..RawEquals::default() }), Some(Summary::Assigns(values()))),
            method(Some(RawEquals::default()), None),
            method(None, None),
        ],
        unresolved: vec![
            Unresolved { name: "take".to_owned(), arity: Arity { least: 2, most: Some(3) } },
            Unresolved { name: "<init>".to_owned(), arity: Arity { least: 1, most: None } },
        ],
        annotations: vec!["a.Ann".to_owned()],
        annotation_values: BTreeMap::new(),
        member_classes: vec!["a.B$C$D".to_owned()],
        sealed: true,
        unresolved_supertype: true,
    }
}

fn entry() -> FileEntry {
    let kinds = [Kind::Class, Kind::Interface, Kind::Enum, Kind::Record, Kind::Annotation];
    let classes = kinds.into_iter().map(|kind| StoredClass { class: Arc::new(class(kind)), digest: "d".to_owned() }).collect();
    FileEntry {
        callables: vec![DeclaredCallable {
            holder: "a.b".to_owned(),
            name: "<init>".to_owned(),
            extension: true,
            parameters: vec![DeclaredParameter { name: "rest".to_owned(), vararg: true, default: false }],
        }],
        names: vec!["a.B".to_owned(), "a.B$C".to_owned()],
        written: vec!["pour".to_owned(), "`when`".to_owned()],
        classes,
        declarations: vec![
            Declaration { binary: "a.B".to_owned(), parent: "C".to_owned(), name: "B".to_owned(), textual: false, unshadowed: vec!["Entity".to_owned()] },
            Declaration { binary: String::new(), parent: "B".to_owned(), name: String::new(), textual: true, unshadowed: Vec::new() },
        ],
        package: Some(PackageInfo { name: "a".to_owned(), annotations: vec!["org.jspecify.annotations.NullMarked".to_owned()] }),
        asked: vec![("java.lang.String".to_owned(), true), ("a.String".to_owned(), false)],
    }
}

#[test]
fn an_entry_comes_back_with_every_field_and_variant() {
    let written = entry();

    let read = decode(&encode(&written)).expect("an entry");

    assert_eq!(format!("{read:?}"), format!("{written:?}"));
    let constants: Vec<u64> = read.classes[0]
        .class
        .fields
        .iter()
        .filter_map(|each| match each.constant {
            Some(ConstantValue::Double(value)) => Some(value.to_bits()),
            _ => None,
        })
        .collect();
    assert_eq!(constants, [0x7ff8_0000_0000_0001, (-0.0_f64).to_bits()]);
}

#[test]
fn an_empty_entry_comes_back() {
    let written = FileEntry { names: Vec::new(), classes: Vec::new(), declarations: Vec::new(), package: None, callables: Vec::new(), written: Vec::new(), asked: Vec::new() };

    assert_eq!(format!("{:?}", decode(&encode(&written))), format!("{:?}", Some(written)));
}

#[test]
fn a_cut_a_changed_or_an_extended_text_is_no_entry() {
    let text = encode(&entry());
    let (digest, body) = text.split_once('\n').expect("a digest line");

    for end in (0..text.len()).filter(|end| text.is_char_boundary(*end)) {
        assert!(decode(&text[..end]).is_none(), "cut at {end}");
    }
    assert!(decode(&format!("{text}0")).is_none(), "trailing text");
    assert!(decode(&text.replacen("a.Ann", "a.Anm", 1)).is_none(), "a changed byte");
    assert!(decode(&format!("{digest}x\n{body}")).is_none(), "a changed digest");
}

#[test]
fn a_body_that_is_not_exactly_an_entry_is_no_entry_even_with_its_own_digest() {
    let text = encode(&entry());
    let body = text.split_once('\n').expect("a digest line").1;
    let signed = |body: &str| format!("{}\n{body}", sha256(body));

    assert!(decode(&signed(body)).is_some());
    for end in (0..body.len()).filter(|end| body.is_char_boundary(*end)) {
        assert!(decode(&signed(&body[..end])).is_none(), "cut at {end}");
    }
    assert!(decode(&signed(&format!("{body}0"))).is_none(), "trailing text");
    assert!(decode(&signed("")).is_none(), "nothing");
}
