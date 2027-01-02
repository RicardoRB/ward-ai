//! The law of Demeter over the native type facts, with the classes of a chain in other files.
use std::collections::BTreeMap;
use std::sync::Arc;
use ward_analysis_api::domain::ir::{AnalysisLanguage, SourceUnit, Span, SyntaxNode};
use ward_analysis_api::domain::port::{LanguageFrontend, TypeFacts};
use ward_analysis_engine::domain::check::{RuleCheck, visits};
use ward_analysis_engine::domain::regex::JavaRegex;
use ward_frontend::infrastructure::java::JavaFrontend;
use ward_frontend::infrastructure::kotlin::KotlinFrontend;
use ward_lang_jvm::domain::checks::metrics::law_of_demeter::LawOfDemeterCheck;
use ward_lang_jvm::domain::types::JavaTypeFacts;
use ward_lang_jvm::infrastructure::types::JdkImage;

const ORDER: (&str, &str) = (
    "shop.Order",
    "package shop;\npublic class Order {\n  public Customer getCustomer() { return null; }\n  public Customer find(int id) { return null; }\n}\n",
);
const CUSTOMER: (&str, &str) = (
    "shop.Customer",
    "package shop;\npublic class Customer {\n  public Address address;\n  public Address getAddress() { return address; }\n  public String getName() { return \"\"; }\n  public void change() {}\n}\n",
);
const ADDRESS: (&str, &str) = (
    "shop.Address",
    "package shop;\npublic class Address {\n  public Street getStreet() { return null; }\n  public void print() {}\n}\n",
);
const STREET: (&str, &str) = ("shop.Street", "package shop;\npublic class Street {\n  public void print() {}\n}\n");
const NODE: (&str, &str) = (
    "shop.Node",
    "package shop;\npublic class Node {\n  public Node getNext() { return this; }\n  public Node getDown() { return this; }\n  public void print() {}\n}\n",
);
const CLASSES: [(&str, &str); 5] = [ORDER, CUSTOMER, ADDRESS, STREET, NODE];

fn app(body: &str) -> String {
    format!("package shop;\nclass App {{\n  private Order order;\n  private Node head;\n  void run(Order given, int n) {{\n{body}\n  }}\n}}\n")
}

fn java(path: &str, text: &str) -> (SourceUnit, SyntaxNode) {
    let unit = SourceUnit::new(path, AnalysisLanguage::Java, text).expect("unit");
    let tree = JavaFrontend.parse(&unit).tree;
    (unit, tree)
}

/// The findings of `check` on the Java `text`, over the native facts of it, the `classes` and the
/// Kotlin files `kotlin`, as `line:column message`.
fn findings(check: &LawOfDemeterCheck, text: &str, classes: &[(&str, &str)], kotlin: &[(&str, &str)]) -> Vec<String> {
    let (unit, tree) = java("src/App.java", text);
    let mut trees = BTreeMap::from([(unit.path().to_owned(), tree.clone())]);
    for (name, source) in classes {
        let (other, parsed) = java(&format!("src/{}.java", name.replace('.', "/")), source);
        trees.insert(other.path().to_owned(), parsed);
    }
    let kotlin: BTreeMap<String, SyntaxNode> = kotlin
        .iter()
        .map(|(path, source)| {
            let other = SourceUnit::new(*path, AnalysisLanguage::Kotlin, *source).expect("unit");
            ((*path).to_owned(), KotlinFrontend.parse(&other).tree)
        })
        .collect();
    let library = Arc::new(JdkImage::from_environment().expect("a JDK to read classes from"));
    let facts = JavaTypeFacts::new(library, Arc::new(KotlinFrontend)).of(trees, &kotlin);
    let spans: Vec<Span> = visits(&tree, &|kind| kind == "expression").iter().map(|visit| visit.node.span).collect();
    let answered = facts.facts_of(&unit, &spans, &check.needs().facts);
    check
        .matches_typed(&tree, &unit, &answered)
        .into_iter()
        .map(|hit| {
            let at = hit.span.expect("span");
            format!("{}:{} {}", at.start_line(), at.start_column(), hit.message)
        })
        .collect()
}

fn check(limit: usize, trusted: &[&str]) -> LawOfDemeterCheck {
    let trusted = trusted.iter().map(|pattern| JavaRegex::new(pattern).expect("pattern")).collect();
    LawOfDemeterCheck::new("{value}".to_owned(), limit, trusted)
}

/// The findings in `body`, the body of a method beside the classes of a shop.
fn found(limit: usize, trusted: &[&str], body: &str) -> Vec<String> {
    findings(&check(limit, trusted), &app(body), &CLASSES, &[])
}

#[test]
fn by_default_a_call_on_a_part_of_a_part_is_near_and_with_limit_one_it_is_not() {
    for call in ["order.getCustomer().change();", "given.getCustomer().change();", "order.getCustomer().getName().trim();"] {
        assert!(found(2, &[], call).is_empty(), "{call}");
    }
    assert_eq!(found(1, &[], "order.getCustomer().change();"), ["6:1 shop.Order"]);
    // the name is a library type, so calling it reports nothing; the customer's getter is the use
    assert_eq!(found(1, &[], "order.getCustomer().getName().trim();"), ["6:1 shop.Order"]);
}

#[test]
fn a_value_that_is_only_taken_is_not_used() {
    for body in ["Address a = order.getCustomer().getAddress();", "use(order.getCustomer().getAddress());"] {
        assert!(found(2, &[], body).is_empty(), "{body}");
    }
}

#[test]
fn with_limit_three_one_more_read_is_near() {
    assert!(found(3, &[], "order.getCustomer().getAddress().print();").is_empty());
    assert_eq!(found(3, &[], "order.getCustomer().getAddress().getStreet().print();"), ["6:1 shop.Address"]);
}

#[test]
fn a_chain_is_reported_once_where_it_first_goes_over_the_limit() {
    let body = "Address a = order.getCustomer().getAddress();\na.print();\na.print();\na.getStreet().print();";

    assert_eq!(found(2, &[], body), ["6:13 shop.Customer"]);
}

#[test]
fn a_loop_reads_the_same_getter_once_and_so_ends() {
    let walk = "Node node = head;\nwhile (n > 0) {\n  node = node.getNext();\n  node.print();\n}";
    let two = "Node node = head;\nwhile (n > 0) {\n  node = node.getNext();\n  node = node.getDown();\n}\nnode.print();";
    let swap = "Node a = head;\nNode b = head;\nwhile (n > 0) {\n  Node t = a;\n  a = b.getNext();\n  b = t;\n}\nb.print();";

    assert!(found(2, &[], walk).is_empty());
    assert_eq!(found(2, &[], two), ["9:10 shop.Node"]);
    assert!(found(2, &[], swap).is_empty());
}

#[test]
fn a_reassigned_local_takes_the_values_that_reach_the_use() {
    let cut = "Address a = order.getCustomer().getAddress();\na = new Address();\na.print();";
    let one_branch = "Address a = new Address();\nif (n > 0) a = order.getCustomer().getAddress();\na.print();";

    assert!(found(2, &[], cut).is_empty());
    assert_eq!(found(2, &[], one_branch), ["7:16 shop.Customer"]);
}

#[test]
fn a_getter_on_a_trusted_type_adds_no_distance() {
    assert!(found(2, &["shop\\.Customer"], "order.getCustomer().getAddress().print();").is_empty());
    assert_eq!(found(2, &["shop\\.Cust"], "order.getCustomer().getAddress().print();"), ["6:1 shop.Customer"]);
}

#[test]
fn a_method_that_is_no_getter_keeps_the_distance_and_a_field_of_another_object_adds_it() {
    assert!(found(2, &[], "order.find(1).getAddress().print();").is_empty());
    assert_eq!(found(2, &[], "order.getCustomer().address.print();"), ["6:1 shop.Customer"]);
}

#[test]
fn a_class_of_the_project_in_kotlin_counts() {
    let text = "class App {\n  Holder held;\n  void run() {\n    held.getPart().getPart().print();\n  }\n}\n";
    let kotlin = "class Holder { fun getPart(): Part = Part() }\nclass Part { fun getPart(): Part = this\n  fun print() {} }\n";

    assert_eq!(findings(&check(2, &[]), text, &[], &[("src/Parts.kt", kotlin)]), ["4:5 Part"]);
}

#[test]
fn a_getter_of_a_class_that_the_project_does_not_declare_adds_no_distance() {
    let text = "class App {\n  elsewhere.Holder held;\n  void run() {\n    held.getPart().getPart().print();\n  }\n}\n";

    assert!(findings(&check(1, &[]), text, &[], &[]).is_empty());
}
