//! The native Swift type facts over small projects, the scenarios of `SwiftTypeFactsTest`.
use std::collections::{BTreeMap, BTreeSet};
use ward_analysis_api::domain::ir::{AnalysisLanguage, SourceUnit, SyntaxNode};
use ward_analysis_api::domain::port::{LanguageFrontend, TypeFacts};
use ward_analysis_api::domain::types::{FactKind, TypeKind, TypeRef, TypeShape};
use ward_frontend::infrastructure::swift::SwiftFrontend;
use ward_lang_swift::domain::dependency::{SwiftProjectLayout, SwiftTarget};
use ward_lang_swift::domain::types::SwiftTypeFacts;

struct Project {
    units: BTreeMap<String, SourceUnit>,
    trees: BTreeMap<String, SyntaxNode>,
    facts: SwiftTypeFacts,
}

fn layout() -> SwiftProjectLayout {
    let target = |name: &str| SwiftTarget { name: name.to_owned(), directories: vec![name.to_owned()], files: Vec::new(), dependencies: Vec::new() };
    SwiftProjectLayout::new(vec![target("Core"), target("Util"), target("App")])
}

fn project(sources: &[(&str, &str)]) -> Project {
    let mut units = BTreeMap::new();
    let mut trees = BTreeMap::new();
    for (path, text) in sources {
        let unit = SourceUnit::new(*path, AnalysisLanguage::Swift, *text).expect("unit");
        trees.insert((*path).to_owned(), SwiftFrontend.parse(&unit).tree);
        units.insert((*path).to_owned(), unit);
    }
    let facts = SwiftTypeFacts::of(layout(), trees.clone());
    Project { units, trees, facts }
}

fn text(node: &SyntaxNode) -> String {
    node.fields.get("text").cloned().unwrap_or_default() + &node.children.iter().map(text).collect::<String>()
}

fn find<'a>(node: &'a SyntaxNode, kind: &str, prefix: &str) -> Option<&'a SyntaxNode> {
    if node.kind == kind && text(node).starts_with(prefix) {
        return Some(node);
    }
    node.children.iter().find_map(|child| find(child, kind, prefix))
}

fn facts(project: &Project, path: &str, kind: &str, prefix: &str, fact: FactKind) -> (Option<TypeRef>, Option<TypeShape>) {
    let node = find(&project.trees[path], kind, prefix).expect("node");
    let found = project.facts.facts_of(&project.units[path], &[node.span], &BTreeSet::from([fact]));
    (found.type_of(&node.span).cloned(), found.shape_of(&node.span).cloned())
}

fn binding(project: &Project, path: &str, prefix: &str) -> Option<String> {
    facts(project, path, "pattern_initializer", prefix, FactKind::Type).0.map(|ty| ty.name)
}

fn shape(project: &Project, path: &str, kind: &str, prefix: &str) -> Option<TypeShape> {
    facts(project, path, kind, prefix, FactKind::Shape).1
}

fn supertypes(project: &Project, path: &str, kind: &str, prefix: &str) -> Vec<String> {
    shape(project, path, kind, prefix).map(|shape| shape.supertypes.into_iter().map(|ty| ty.name).collect()).unwrap_or_default()
}

#[test]
fn an_annotated_binding_resolves_to_a_type_in_another_module() {
    let project = project(&[("Core/User.swift", "struct User {}\n"), ("App/Screen.swift", "import Core\nlet user: User = User()\n")]);
    assert_eq!(binding(&project, "App/Screen.swift", "user").as_deref(), Some("Core.User"));
}

#[test]
fn an_extension_conformance_adds_a_supertype_across_files() {
    let project = project(&[
        ("App/Repo.swift", "class Repo {}\n"),
        ("App/Store.swift", "protocol Store {}\n"),
        ("App/Ext.swift", "extension Repo: Store {}\n"),
    ]);
    assert_eq!(supertypes(&project, "App/Repo.swift", "class_declaration", "classRepo"), ["App.Store"]);
    let store = shape(&project, "App/Store.swift", "protocol_declaration", "protocolStore").expect("shape");
    assert_eq!(store.kind, TypeKind::Interface);
}

#[test]
fn a_protocol_conformance_resolves_across_modules() {
    let project = project(&[("Core/Renderable.swift", "protocol Renderable {}\n"), ("App/View.swift", "import Core\nclass View: Renderable {}\n")]);
    assert_eq!(supertypes(&project, "App/View.swift", "class_declaration", "classView"), ["Core.Renderable"]);
}

#[test]
fn a_nested_type_resolves_in_its_enclosing_scope_and_literals_give_standard_types() {
    let project = project(&[("App/Outer.swift", "struct Outer {\n  struct Inner {}\n  let inner: Inner = Inner()\n  let count = 3\n  let name = \"n\"\n}\n")]);
    assert_eq!(binding(&project, "App/Outer.swift", "inner").as_deref(), Some("App.Outer.Inner"));
    assert_eq!(binding(&project, "App/Outer.swift", "count").as_deref(), Some("Int"));
    assert_eq!(binding(&project, "App/Outer.swift", "name").as_deref(), Some("String"));
}

#[test]
fn declaration_shapes_report_kind_finalness_and_abstractness() {
    let project = project(&[("App/Kinds.swift", "enum Mode {\n  case a\n}\nprotocol Shape {}\n"), ("App/Token.swift", "final class Token {}\nclass Open {}\n")]);
    let mode = shape(&project, "App/Kinds.swift", "enum_declaration", "enumMode").expect("enum");
    assert_eq!((mode.kind, mode.is_final), (TypeKind::Enum, true));
    let protocol = shape(&project, "App/Kinds.swift", "protocol_declaration", "protocolShape").expect("protocol");
    assert_eq!((protocol.kind, protocol.is_abstract), (TypeKind::Interface, true));
    let token = shape(&project, "App/Token.swift", "class_declaration", "finalclassToken").expect("final class");
    assert_eq!((token.kind, token.is_final), (TypeKind::Class, true));
    let open = shape(&project, "App/Token.swift", "class_declaration", "classOpen").expect("class");
    assert!(!open.is_final);
}

#[test]
fn a_name_two_imported_modules_declare_and_a_local_type_resolve_to_nothing() {
    let project = project(&[
        ("Core/Box.swift", "struct Box {}\n"),
        ("Util/Box.swift", "struct Box {}\n"),
        ("App/Use.swift", "import Core\nimport Util\nlet box: Box = Box()\nfunc f() {\n  struct Local {}\n  let local: Local = Local()\n}\n"),
    ]);
    assert_eq!(binding(&project, "App/Use.swift", "box"), None);
    assert_eq!(binding(&project, "App/Use.swift", "local"), None);
}

#[test]
fn the_project_digest_is_the_same_for_the_same_files() {
    let sources: Vec<(String, String)> = (0..40).map(|n| (format!("Core/T{n}.swift"), format!("class T{n} {{}}\nstruct S{n} {{}}\n"))).collect();
    let borrowed: Vec<(&str, &str)> = sources.iter().map(|(path, text)| (path.as_str(), text.as_str())).collect();
    let digests: BTreeSet<String> = (0..4).map(|_| project(&borrowed).facts.project_digest()).collect();
    assert_eq!(digests.len(), 1, "the digest is part of every cache key, so it must not change between runs");
}
