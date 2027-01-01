//! Where `ward:swift/redundant-nil-coalescing` looks for the declaration that types an operand.
use ward_analysis_api::domain::ir::{AnalysisLanguage, SourceUnit};
use ward_analysis_engine::domain::check::RuleCheck;
use ward_lang_swift::domain::checks::nil_coalescing::RedundantNilCoalescing;
use ward_lang_swift::infrastructure::fragment::parse_fragment;

/// The lines the rule reports in `source`.
fn reported(source: &str) -> Vec<usize> {
    let root = parse_fragment(source).expect("the source parses");
    let unit = SourceUnit::new("Sample.swift".to_owned(), AnalysisLanguage::Swift, source).expect("unit");
    let check = RedundantNilCoalescing { message: "redundant".to_owned() };
    check.matches(&root, &unit).iter().filter_map(|found| found.span).map(|span| span.start_line()).collect()
}

#[test]
fn a_property_types_the_reads_in_an_extension_of_its_type() {
    let source = "struct User { var nick: String? }\nextension User {\n    func a() { _ = self.nick ?? nil }\n    func b() { _ = nick ?? nil }\n}\n";
    assert_eq!(reported(source), vec![3, 4]);
}

#[test]
fn a_property_of_another_type_types_nothing() {
    let source = "struct User { var nick: String? }\nstruct Team {\n    func a() { _ = self.nick ?? nil }\n    func b() { _ = nick ?? nil }\n}\n";
    assert!(reported(source).is_empty());
}

#[test]
fn a_parameter_types_only_the_reads_of_its_function() {
    let source = "func a(nick: String?) { _ = nick ?? nil }\nfunc b() { _ = nick ?? nil }\n";
    assert_eq!(reported(source), vec![1]);
}

#[test]
fn the_nearest_declaration_of_a_name_is_the_one_read() {
    let source = "struct User {\n    var nick: Int??\n    func a(nick: Int?) { _ = nick ?? nil }\n    func b() { _ = nick ?? nil }\n}\n";
    assert_eq!(reported(source), vec![3]);
}

#[test]
fn a_member_the_file_does_not_show_may_hide_an_outer_value() {
    let source = "let nick: Int? = nil\nclass User: Person {\n    func a() { _ = nick ?? nil }\n}\nstruct Team {\n    func a() { _ = nick ?? nil }\n}\n";
    assert_eq!(reported(source), vec![6]);
}

#[test]
fn self_reads_the_members_of_the_nearest_type_only() {
    let source = "let nick: Int? = nil\nstruct User {\n    func a(nick: Int?) { _ = self.nick ?? nil }\n}\n";
    assert!(reported(source).is_empty());
}

#[test]
fn a_local_is_read_only_after_its_declaration() {
    let source = "func a(nick: Int?) {\n    _ = nick ?? nil\n    let nick = nick ?? nil\n    _ = nick ?? nil\n}\n";
    assert_eq!(reported(source), vec![2, 3]);
}

#[test]
fn a_call_reads_the_functions_it_can_see() {
    let source = "func load() -> Int? { nil }\nstruct User { func load() -> Int?? { nil } }\nfunc a() { _ = load() ?? nil }\nfunc b(load: () -> Int??) { _ = load() ?? nil }\n";
    assert_eq!(reported(source), vec![3]);
}

#[test]
fn types_of_one_name_in_different_types_are_different() {
    let source = "struct A { struct Code { var digit: Int? } }\nstruct B { struct Code { var digit: Int?? } }\nextension A.Code {\n    func a() { _ = digit ?? nil }\n}\nextension B.Code {\n    func a() { _ = digit ?? nil }\n}\n";
    assert_eq!(reported(source), vec![4]);
}

#[test]
fn a_statement_binds_only_where_the_language_does() {
    let source = "func a(n: Int?, s: Source) {
    if let n = n ?? nil { _ = n ?? nil } else { _ = n ?? nil }
    while let n = s.next { _ = n ?? nil }
    for n in [n ?? nil] { _ = n ?? nil }
    do { try s.go() } catch let n { _ = n ?? nil }
    _ = n ?? nil
    guard let n = s.value else { return _ = n ?? nil }
    _ = n ?? nil
}\n";
    assert_eq!(reported(source), vec![2, 2, 4, 6, 7]);
}

#[test]
fn a_setter_an_observer_and_a_catch_bind_their_own_names() {
    let source = "struct S {
    var newValue: Int?
    var oldValue: Int?
    var error: Int?
    var a: Int { get { newValue ?? nil } set { _ = newValue ?? nil } }
    var b: Int = 0 { willSet { _ = newValue ?? nil } didSet { _ = oldValue ?? nil } }
    var c: Int { get { 0 } set(v) { _ = newValue ?? nil } }
    func d() { do { try go() } catch { _ = error ?? nil } }
    func e() { do { try go() } catch Failure.bad { _ = error ?? nil } }
}\n";
    assert_eq!(reported(source), vec![5, 7, 9]);
}

#[test]
fn a_local_function_may_read_a_later_local() {
    let source = "let n: Int? = nil\nfunc a() {\n    func b() { _ = n ?? nil }\n    let n: Int?? = nil\n}\nfunc c() {\n    _ = n ?? nil\n    let n: Int?? = nil\n}\n";
    assert_eq!(reported(source), vec![7]);
}
