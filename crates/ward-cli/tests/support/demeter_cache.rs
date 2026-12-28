//! The warm and cold runs of `ward:java/law-of-demeter` after edits of what another file declares.
use crate::configuration;
use crate::edited_project::Project;

const JAVA_SHIP: &str = "package shop;\n\nclass Ship {\n    Order order;\n\n    void label() {\n        order.getCustomer().getAddress().print();\n    }\n}\n";
const JAVA_ORDER: &str = "package shop;\n\npublic class Order {\n    public Customer getCustomer() {\n        return null;\n    }\n}\n";
const JAVA_CUSTOMER: &str = "package shop;\n\npublic class Customer {\n    public Address getAddress() {\n        return null;\n    }\n}\n";
const JAVA_ADDRESS: &str = "package shop;\n\npublic class Address {\n    public void print() {\n    }\n}\n";

/// Whether the project declares a type, and what its getters are called, is part of what the
/// law-of-demeter findings of a file read.
#[test]
fn java_a_type_the_project_starts_to_declare_and_its_getters_are_part_of_the_cache_key() {
    let (ship, order) = ("src/main/java/shop/Ship.java", "src/main/java/shop/Order.java");
    let (customer, address) = ("src/main/java/shop/Customer.java", "src/main/java/shop/Address.java");
    let warm = Project::new(&[(ship, JAVA_SHIP), (customer, JAVA_CUSTOMER), (address, JAVA_ADDRESS)]);
    for (path, text) in &configuration("**/*.java", "java.law-of-demeter") {
        warm.write(path, text);
    }
    let (base, _) = warm.check();
    assert!(base.is_empty(), "Order is not declared: {base:?}");
    let renamed = JAVA_CUSTOMER.replace("getAddress", "home");
    let edits = [(order, JAVA_ORDER, 1), (customer, renamed.as_str(), 0), (customer, JAVA_CUSTOMER, 1), (order, "package shop;\n", 0)];
    for (path, text, expected) in edits {
        warm.write(path, text);
        let (found, _) = warm.check();
        let (cold, _) = warm.cold().check();
        assert_eq!(found, cold, "{path}: warm and cold differ");
        assert_eq!(found.len(), expected, "{path}: {found:?}");
    }
}
