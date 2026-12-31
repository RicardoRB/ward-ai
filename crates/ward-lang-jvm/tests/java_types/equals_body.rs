//! What the body of an `equals(Object)` does, read from the source or from the class files of the
//! JDK that runs the tests.
use crate::probe::Probe;
use std::sync::Arc;
use ward_analysis_api::domain::ir::Span;
use ward_analysis_api::domain::types::{CallTarget, EqualsBody, TypeMembers};
use ward_lang_jvm::domain::types::JvmLibrary;
use ward_lang_jvm::infrastructure::types::jdk_for_release;

/// The `equals(Object)` a value of the type uses, as its members list it.
fn equals_of(members: &TypeMembers) -> Option<&CallTarget> {
    let object = |m: &&CallTarget| m.name == "equals" && m.parameters.len() == 1 && m.parameters[0].name == "java.lang.Object";
    members.methods.iter().find(object).or_else(|| members.inherited_methods.iter().find(object))
}

fn expression_body(probe: &Probe, token: &str) -> Option<EqualsBody> {
    let span = probe.span(token);
    let facts = probe.at(&span);
    equals_of(facts.members_of(&span)?)?.body.equals.as_deref().cloned()
}

/// The facts of `new Subject()` over `classes`, which declare `Subject`.
fn subject(classes: &str) -> Option<EqualsBody> {
    let text = format!("package app;\n{classes}\nclass App {{\n  Object run() {{ return new Subject(); }}\n}}\n");
    expression_body(&Probe::of(&text), "new Subject()")
}

fn equals_class(equals: &str) -> String {
    format!("class Subject {{\n  public boolean equals(Object o) {{ {equals} }}\n}}")
}

#[test]
fn only_a_comparison_with_this_is_identity() {
    for equals in ["return this == o;", "return (o == this);"] {
        assert!(subject(&equals_class(equals)).expect(equals).identity, "{equals}");
    }
    for equals in ["return this == o || o instanceof Subject;", "if (o == null) return false; return this == o;", "return o != this;"] {
        assert!(!subject(&equals_class(equals)).expect(equals).identity, "{equals}");
    }
}

#[test]
fn a_comparison_of_both_classes_is_seen() {
    for equals in ["return o != null && getClass() == o.getClass();", "if (o == null || o.getClass() != this.getClass()) return false; return true;"] {
        assert!(subject(&equals_class(equals)).expect(equals).compares_class, "{equals}");
    }
    for equals in ["return o.getClass() == Subject.class;", "return o instanceof Subject;"] {
        assert!(!subject(&equals_class(equals)).expect(equals).compares_class, "{equals}");
    }
}

#[test]
fn the_inherited_equals_counts_when_equality_needs_it() {
    let parent = "class Base {\n  public boolean equals(Object o) { return o != null && getClass() == o.getClass(); }\n}\n";
    let child = |equals: &str| subject(&format!("{parent}class Subject extends Base {{\n  public boolean equals(Object o) {{ {equals} }}\n}}")).expect("a body");
    for equals in ["return super.equals(o);", "return o instanceof Subject && super.equals(o);", "if (o == null || !super.equals(o)) { return false; } return true;"] {
        assert!(child(equals).compares_class, "{equals}");
    }
    for equals in ["return o instanceof Subject || super.equals(o);", "return o instanceof Subject;", "if (!super.equals(o)) { return o != null; } return true;"] {
        assert!(!child(equals).compares_class, "{equals}");
    }
    let identity = subject("class Base {\n  public boolean equals(Object o) { return this == o; }\n}\nclass Subject extends Base {\n  public boolean equals(Object o) { return super.equals(o); }\n}");
    assert!(identity.expect("a body").identity);
    assert!(subject("class Subject {\n  public boolean equals(Object o) { return super.equals(o); }\n}").expect("a body").identity);
}

#[test]
fn accessors_are_followed_through_casts_bindings_and_getters() {
    let classes = "class Subject {\n  int left() { return 1; }\n  int key() { return left(); }\n  int right() { return 2; }\n  int size() { return 3; }\n  int other() { return 4; }\n  public boolean equals(Object o) {\n    if (!(o instanceof Subject that)) return false;\n    var same = (Subject) o;\n    return that.key() == key() && same.right() == this.right() && ((Subject) o).size() == 3 && o.hashCode() == 0;\n  }\n}";
    assert_eq!(subject(classes).expect("a body").accessors, ["hashCode", "key", "left", "right", "size"]);
}

#[test]
fn jdk_classes_are_read_from_their_code() {
    let text = "package app;\nclass App {\n  void run(java.text.MessageFormat format, Object plain, java.util.AbstractList<String> list, java.util.AbstractMap<String, String> items) {\n    use(format); use(plain); use(list); use(items);\n  }\n}\n";
    let signatures: Arc<dyn JvmLibrary> = jdk_for_release(Some(17)).expect("a JDK to read classes from");
    for probe in [Probe::of(text), Probe::over(signatures, text, &[])] {
        let argument = |token: &str| argument_body(&probe, text, token);
        let format = argument("format").expect("MessageFormat");
        assert!(format.compares_class && !format.identity);
        assert!(argument("plain").expect("Object").identity);
        assert!(!argument("list").expect("AbstractList").identity);
        let items = argument("items").expect("AbstractMap");
        assert!(!items.identity && items.accessors.contains(&"size".to_owned()), "{:?}", items.accessors);
    }
}

#[test]
fn the_types_an_equals_accepts_are_the_ones_its_file_names() {
    let accepts = |test: &str| subject(&format!("class Other {{}}\n{}", equals_class(test))).expect(test).accepts;
    assert_eq!(accepts("return o instanceof Other;"), ["app.Other"]);
    assert_eq!(accepts("return o instanceof java.util.List<?> list && list.isEmpty();"), ["java.util.List"]);
    assert_eq!(accepts("return o instanceof Missing;"), ["?Missing"]);
}

/// The body for the argument of `use(token)` in `text`.
fn argument_body(probe: &Probe, text: &str, token: &str) -> Option<EqualsBody> {
    let start = text.find(&format!("use({token})")).expect("a use") + "use(".len();
    let span = Span::from_byte_range(text, start..start + token.len()).expect("span");
    let facts = probe.at(&span);
    equals_of(facts.members_of(&span)?)?.body.equals.as_deref().cloned()
}
