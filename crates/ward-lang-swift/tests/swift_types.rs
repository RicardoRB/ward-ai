//! The native Swift type facts over small projects, the scenarios of `SwiftTypeFactsTest`.
use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, Mutex};
use ward_analysis_api::domain::ir::{AnalysisLanguage, SourceUnit, SyntaxNode};
use ward_analysis_api::domain::port::{AnalysisCache, LanguageFrontend, ParseResult, ProjectContext, TypeFacts, WorkLimit};
use ward_analysis_api::domain::types::{FactKind, TypeKind, TypeRef, TypeShape};
use ward_frontend::infrastructure::swift::SwiftFrontend;
use ward_lang_swift::domain::dependency::{SwiftProjectLayout, SwiftTarget};
use ward_lang_swift::application::types::SwiftTypeFacts;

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
    let listed: Vec<SourceUnit> = units.values().cloned().collect();
    let facts = SwiftTypeFacts::of(layout(), &listed, Arc::new(SwiftFrontend));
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

/// The digest of what the facts of `path` read of the other files.
fn digest(sources: &[(&str, &str)], path: &str) -> String {
    let project = project(sources);
    project.facts.unit_digest(&project.units[path])
}

const SCREEN: (&str, &str) = ("App/Screen.swift", "import Core\nlet user: User = User()\nfunc f() {\n  let kept = Kept()\n}\n");

#[test]
fn what_a_file_reads_of_the_others_is_the_same_for_the_same_files() {
    let digests: BTreeSet<String> = (0..4).map(|_| digest(&[SCREEN, ("Core/User.swift", "class User: Base {}\nclass Base {}\n")], SCREEN.0)).collect();
    assert_eq!(digests.len(), 1, "the digest is part of the cache key of the file, so it must not change between runs");
}

#[test]
fn what_a_file_reads_changes_with_the_types_it_names_and_with_no_other() {
    let base = digest(&[SCREEN, ("Core/User.swift", "struct User {}\n")], SCREEN.0);
    let with = |text: &str| digest(&[SCREEN, ("Core/User.swift", text)], SCREEN.0);
    for same in ["// a comment\nstruct User {}\n", "struct User {\n  func f() {\n    let a = 1\n    struct Local {}\n  }\n}\n", "import Util\nstruct User {}\nstruct Other {}\n"] {
        assert_eq!(with(same), base, "{same}");
    }
    for changed in ["struct Person {}\n", "class User {}\n", "struct User<T> {}\n", "struct User: Base {}\nprotocol Base {}\n", "struct User {}\nstruct Kept {}\n", "struct User {}\nstruct User {}\n"] {
        assert_ne!(with(changed), base, "{changed}");
    }
}

#[test]
fn an_extension_in_another_file_changes_what_the_declaring_file_reads() {
    let repo = ("App/Repo.swift", "class Repo {}\n");
    let store = ("App/Store.swift", "protocol Store {}\n");
    let alone = digest(&[repo, store], repo.0);
    assert_ne!(digest(&[repo, store, ("App/Ext.swift", "extension Repo: Store {}\n")], repo.0), alone);
    assert_eq!(digest(&[repo, store, ("App/Ext.swift", "extension Repo {}\n")], repo.0), alone);
}

#[test]
fn a_file_that_names_no_type_of_the_project_reads_nothing() {
    assert_eq!(digest(&[("App/Use.swift", "let count: Int = 3\nprint(count)\n"), ("App/A.swift", "struct A {}\n")], "App/Use.swift"), "");
}

/// Counts the files it parses.
#[derive(Default)]
struct Counting(Mutex<Vec<String>>);

impl LanguageFrontend for Counting {
    fn parse(&self, unit: &SourceUnit) -> ParseResult {
        self.0.lock().expect("lock").push(unit.path().to_owned());
        SwiftFrontend.parse(unit)
    }
}

/// The entries written, in order.
#[derive(Default)]
struct Written(Mutex<Vec<(String, String)>>);

impl AnalysisCache for Written {
    fn read(&self, wanted: &str) -> Option<String> {
        let entries = self.0.lock().expect("lock");
        entries.iter().find(|(key, _)| key == wanted).map(|(_, value)| value.clone())
    }

    fn write(&self, key: &str, value: &str) {
        self.0.lock().expect("lock").push((key.to_owned(), value.to_owned()));
    }
}

/// The facts of `sources` through `cache`, and the files that were parsed for them.
fn cached_facts(sources: &[(&str, &str)], cache: &Arc<Written>) -> (Arc<dyn TypeFacts>, Vec<SourceUnit>, Vec<String>) {
    let units: Vec<SourceUnit> = sources.iter().map(|(path, text)| SourceUnit::new(*path, AnalysisLanguage::Swift, *text).expect("unit")).collect();
    let frontend = Arc::new(Counting::default());
    let context = ProjectContext::new(units.clone(), BTreeMap::new(), Arc::clone(&frontend) as Arc<dyn LanguageFrontend>, Arc::new(WorkLimit::serial()));
    let facts = SwiftTypeFacts::new(Arc::new(|_| layout())).for_project(&context.with_cache(Arc::clone(cache) as Arc<dyn AnalysisCache>)).expect("facts");
    let parsed = frontend.0.lock().expect("lock").clone();
    (facts, units, parsed)
}

#[test]
fn a_run_over_a_cache_parses_only_the_files_whose_text_changed() {
    let cache = Arc::new(Written::default());
    let user = |text: &'static str| [SCREEN, ("Core/User.swift", text)];
    let (cold, units, parsed) = cached_facts(&user("struct User {}\n"), &cache);
    assert_eq!(parsed, [SCREEN.0, "Core/User.swift"]);
    let (warm, _, parsed) = cached_facts(&user("struct User {}\n"), &cache);
    assert!(parsed.is_empty(), "{parsed:?}");
    assert_eq!(warm.unit_digest(&units[0]), cold.unit_digest(&units[0]));
    let (_, _, parsed) = cached_facts(&user("struct User {} // a comment\n"), &cache);
    assert_eq!(parsed, ["Core/User.swift"]);
}

#[test]
fn a_file_that_does_not_parse_is_not_kept() {
    let cache = Arc::new(Written::default());
    for _ in 0..2 {
        let (_, _, parsed) = cached_facts(&[("App/Bad.swift", "struct {{{\n")], &cache);
        assert_eq!(parsed, ["App/Bad.swift"]);
    }
    assert!(cache.0.lock().expect("lock").is_empty());
}

#[test]
fn facts_over_a_given_tree_parse_nothing_and_answer_as_facts_that_parse() {
    let unit = SourceUnit::new("App/a.swift", AnalysisLanguage::Swift, "class A {}\nfunc f() { let a = A() }\n").expect("unit");
    let tree = SwiftFrontend.parse(&unit).tree;
    let span = find(&tree, "pattern_initializer", "a").expect("binding").span;
    let kinds = BTreeSet::from([FactKind::Type]);
    let frontend = Arc::new(Counting::default());
    let facts = SwiftTypeFacts::of(layout(), std::slice::from_ref(&unit), Arc::clone(&frontend) as Arc<dyn LanguageFrontend>);
    let parses = || frontend.0.lock().expect("lock").len();
    let before = parses();
    let given = facts.facts_in(&unit, Some(&tree), &[span], &kinds);
    assert_eq!(parses(), before);
    assert_eq!(given.type_of(&span).map(|ty| ty.name.as_str()), Some("App.A"));
    assert_eq!(given.at(&span), facts.facts_of(&unit, &[span], &kinds).at(&span));
    assert_eq!(parses(), before + 1);
}
