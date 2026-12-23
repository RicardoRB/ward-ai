//! The law of Demeter over the real Java type facts, with the classes of the chain in other files.
#[path = "common/probe.rs"]
mod probe;

use probe::Probe;
use ward_lang_jvm::domain::checks::law_of_demeter::finder;

const PART: &str = "package shop;\npublic class Part {\n  public void use() {}\n}\n";

fn reported(owner: &str, text: &str) -> usize {
    let probe = Probe::new(text, &[("shop.Part", PART), ("shop.Owner", owner)]);
    let facts = probe.every_expression();
    finder(Vec::new())(&probe.tree(), &facts).len()
}

fn caller(chain: &str) -> String {
    format!("package shop;\nclass App {{\n  void run(Owner owner) {{\n    {chain};\n  }}\n}}\n")
}

#[test]
fn a_method_of_another_file_that_returns_a_field_or_a_new_object_is_no_reach() {
    let owner = "package shop;\npublic class Owner {\n  private Part held;\n  public Part part() { return held; }\n  public Part fresh() { return create(); }\n  private Part create() { Part made = new Part(); return made; }\n}\n";

    assert_eq!(reported(owner, &caller("owner.part().use()")), 0);
    assert_eq!(reported(owner, &caller("owner.fresh().use()")), 0);
    let made = "package shop;\npublic class Owner {\n  public Part made(int size) { return new Part(); }\n  public Part made(String name) { return new Part(); }\n  public Part picked(int size) { return new Part(); }\n  public Part picked(String name) { return Shelf.current; }\n}\nclass Shelf { static Part current; }\n";
    assert_eq!(reported(made, &caller("owner.made(1).use()")), 0);
    assert_eq!(reported(made, &caller("owner.picked(1).use()")), 1);
}

#[test]
fn a_method_that_returns_a_part_of_something_else_is_a_reach() {
    let owner = "package shop;\npublic class Owner {\n  private Owner next;\n  public Part found() { return next.lookup(); }\n  public Part lookup() { return null; }\n}\n";

    assert_eq!(reported(owner, &caller("owner.found().use()")), 1);
}

#[test]
fn a_private_field_of_a_superclass_counts_and_an_override_decides_for_itself() {
    let base = "package shop;\npublic class Base {\n  private Part held;\n  public Part part() { return held; }\n}\n";
    let owner = "package shop;\npublic class Owner extends Base {\n}\n";
    let over = "package shop;\npublic class Owner extends Base {\n  Owner next;\n  @Override public Part part() { return next.part(); }\n}\n";
    let with_base = |owner: &str| {
        let probe = Probe::new(&caller("owner.part().use()"), &[("shop.Part", PART), ("shop.Base", base), ("shop.Owner", owner)]);
        let facts = probe.every_expression();
        finder(Vec::new())(&probe.tree(), &facts).len()
    };

    assert_eq!(with_base(owner), 0);
    assert_eq!(with_base(over), 1);
}

#[test]
fn an_interface_accessor_with_a_setter_twin_and_a_choice_of_own_data_are_no_reach() {
    let pair = "package shop;\npublic interface Owner {\n  Part part();\n  Owner part(Part part);\n  Part other();\n}\n";
    let choice = "package shop;\npublic class Owner {\n  private static final Part NONE = new Part();\n  public Part end(boolean set) { return set ? make() : NONE; }\n  private Part make() { return new Part(); }\n}\n";

    assert_eq!(reported(pair, &caller("owner.part().use()")), 0);
    assert_eq!(reported(pair, &caller("owner.other().use()")), 1);
    assert_eq!(reported(choice, &caller("owner.end(true).use()")), 0);
}

#[test]
fn a_method_that_returns_its_own_object_behind_a_cast_is_no_reach() {
    let owner = "package shop;\npublic class Owner {\n  public Part cast() { return (Part) (Object) this; }\n  public Part self() { return (Part) this; }\n}\n";

    assert_eq!(reported(owner, &caller("owner.self().use()")), 0);
    assert_eq!(reported(owner, &caller("owner.cast().use()")), 1);
}
