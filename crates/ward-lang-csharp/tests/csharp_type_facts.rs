//! The type facts of small multi-file C# projects.

use std::collections::{BTreeMap, BTreeSet};
use ward_analysis_api::domain::ir::{AnalysisLanguage, SourceUnit, SyntaxNode};
use ward_analysis_api::domain::port::TypeFacts;
use ward_analysis_api::domain::types::{FactKind, SpanFacts};
use std::sync::Arc;
use ward_lang_csharp::domain::types::{CSharpTypeFacts, ProjectSettings};
use ward_analysis_api::domain::port::LanguageFrontend;
use ward_analysis_api::domain::types::{Accessibility, ParameterModifier, TypeRef};
use ward_frontend::infrastructure::csharp::CSharpFrontend;

struct Project {
    facts: CSharpTypeFacts,
    trees: BTreeMap<String, SyntaxNode>,
    units: BTreeMap<String, SourceUnit>,
}

fn project(files: &[(&str, &str)]) -> Project {
    project_with(files, Vec::new())
}

fn settings(frameworks: &[&str], implicit: bool) -> ProjectSettings {
    ProjectSettings {
        target_frameworks: frameworks.iter().map(|f| (*f).to_owned()).collect(),
        sdk: Some("Microsoft.NET.Sdk".to_owned()),
        implicit_usings: implicit,
        ..ProjectSettings::default()
    }
}

fn project_with(files: &[(&str, &str)], settings: Vec<ProjectSettings>) -> Project {
    let units: BTreeMap<String, SourceUnit> =
        files.iter().map(|&(path, text)| (path.to_owned(), SourceUnit::new(path, AnalysisLanguage::CSharp, text).expect("unit"))).collect();
    let trees: BTreeMap<String, SyntaxNode> = units.iter().map(|(path, unit)| (path.clone(), CSharpFrontend.parse(unit).tree)).collect();
    let all: Vec<SourceUnit> = units.values().cloned().collect();
    Project { facts: CSharpTypeFacts::of_with(&all, Arc::new(CSharpFrontend), settings), trees, units }
}

fn find<'t>(node: &'t SyntaxNode, kind: &str, written: &str, found: &mut Option<&'t SyntaxNode>) {
    let own = ward_lang_csharp::domain::syntax::text(node);
    let same = written.strip_suffix('*').map_or(own == written, |prefix| own.starts_with(prefix));
    if found.is_none() && node.kind == kind && same {
        *found = Some(node);
    }
    node.children.iter().for_each(|c| find(c, kind, written, found));
}

impl Project {
    fn facts_at(&self, file: &str, kind: &str, written: &str) -> SpanFacts {
        let mut node = None;
        find(&self.trees[file], kind, written, &mut node);
        let span = node.unwrap_or_else(|| panic!("no {kind} {written}")).span;
        let kinds = BTreeSet::from([FactKind::Type, FactKind::Shape, FactKind::Members]);
        self.facts.facts_of(&self.units[file], &[span], &kinds).at(&span).clone()
    }

    fn type_at(&self, file: &str, kind: &str, written: &str) -> Option<String> {
        self.facts_at(file, kind, written).ty.map(|ty| ty.display())
    }
}

const MODELS: (&str, &str) = ("Models.cs", "namespace Shop.Models { public class Order { public int Id; } public struct Money {} }");

#[test]
fn a_parameter_resolves_through_a_using_and_a_block_namespace() {
    let p = project(&[MODELS, ("App.cs", "using Shop.Models;\nnamespace Shop.App { class S { void M(Order o, string s, int[] n) { } } }")]);
    assert_eq!(p.type_at("App.cs", "parameter", "Ordero").as_deref(), Some("Shop.Models.Order"));
    assert_eq!(p.type_at("App.cs", "parameter", "strings").as_deref(), Some("System.String"));
    assert_eq!(p.type_at("App.cs", "parameter", "int[]n").as_deref(), Some("System.Int32[]"));
}

#[test]
fn a_file_scoped_namespace_and_the_enclosing_namespaces_are_searched() {
    let p = project(&[MODELS, ("App.cs", "namespace Shop;\nclass S { Models.Order a; Shop.Models.Order b; Missing c; }")]);
    assert_eq!(p.type_at("App.cs", "type_", "Models.Order").as_deref(), Some("Shop.Models.Order"));
    assert_eq!(p.type_at("App.cs", "type_", "Shop.Models.Order").as_deref(), Some("Shop.Models.Order"));
    assert_eq!(p.type_at("App.cs", "type_", "Missing"), None);
}

#[test]
fn global_static_and_alias_usings_bring_names_in() {
    let p = project(&[
        MODELS,
        ("Global.cs", "global using Shop.Models;"),
        ("A.cs", "class A { Order o; }"),
        ("B.cs", "using O = Shop.Models.Order;\nusing static System.Math;\nclass B { O o; Money m; }"),
        ("C.cs", "using Shop.Models;\nnamespace X { class C { Money? m; } }"),
    ]);
    assert_eq!(p.type_at("A.cs", "type_", "Order").as_deref(), Some("Shop.Models.Order"));
    assert_eq!(p.type_at("B.cs", "type_", "O").as_deref(), Some("Shop.Models.Order"));
    assert_eq!(p.type_at("C.cs", "type_", "Money?").as_deref(), Some("System.Nullable"));
}

#[test]
fn partial_types_merge_across_files_and_a_nested_type_is_found_in_a_base() {
    let p = project(&[
        ("A.cs", "namespace N { public partial class K : Root { public int a; } }"),
        ("B.cs", "namespace N { public partial class K { private string b; void M() { Inner i; } } }"),
        ("Root.cs", "namespace N { public class Root { public class Inner {} protected long r; } }"),
    ]);
    let facts = p.facts_at("B.cs", "class_declaration", "classK{private*");
    let members = facts.members.expect("members");
    assert_eq!(members.fields.iter().map(|f| f.name.as_str()).collect::<Vec<_>>(), ["a", "b"]);
    assert_eq!(members.inherited_fields.iter().map(|f| f.name.as_str()).collect::<Vec<_>>(), ["r"]);
    assert_eq!(p.type_at("B.cs", "type_", "Inner").as_deref(), Some("N.Root.Inner"));
}

#[test]
fn locals_this_fields_and_new_have_their_declared_types() {
    let source = "namespace N { class Order {} class K { Order f; Order P { get; set; }\n void M(Order p) { var a = new Order(); Order b = null; var c = this; var d = f; var e = this.P; var g = p; } } }";
    let p = project(&[("K.cs", source)]);
    for (name, expected) in [("a", "N.Order"), ("b", "N.Order"), ("c", "N.K"), ("d", "N.Order"), ("e", "N.Order"), ("g", "N.Order")] {
        assert_eq!(p.facts_at_declarator("K.cs", name).as_deref(), Some(expected), "{name}");
    }
}

impl Project {
    fn facts_at_declarator(&self, file: &str, name: &str) -> Option<String> {
        let mut found: Option<&SyntaxNode> = None;
        declarator(&self.trees[file], name, &mut found);
        let span = found?.span;
        let kinds = BTreeSet::from([FactKind::Type]);
        self.facts.facts_of(&self.units[file], &[span], &kinds).at(&span).ty.as_ref().map(|t| t.display())
    }
}

fn declarator<'t>(node: &'t SyntaxNode, name: &str, found: &mut Option<&'t SyntaxNode>) {
    if found.is_none() && node.kind == "local_variable_declarator" && ward_lang_csharp::domain::syntax::name_text(node) == name {
        *found = Some(node);
    }
    node.children.iter().for_each(|c| declarator(c, name, found));
}

#[test]
fn a_name_the_project_cannot_see_through_is_unknown() {
    let source = "namespace N { class Order {} class Other {} class K { Order f; void M(Func<Other, int> g) { var h = f; g = (f) => 1; var x = f; } } }";
    let p = project(&[("K.cs", source)]);
    // `f` is also a lambda parameter, so a bare `f` cannot be told from the field.
    assert_eq!(p.facts_at_declarator("K.cs", "h"), None);
    assert_eq!(p.facts_at_declarator("K.cs", "x"), None);
}

#[test]
fn a_type_of_the_library_is_unknown_and_so_is_one_hidden_by_an_inner_using() {
    let p = project(&[
        ("Models.cs", "namespace Shop { public class Order {} }"),
        ("K.cs", "using System.Text;\nnamespace Shop.App { class K { StringBuilder b; Order o; } }"),
        ("Hidden.cs", "namespace Shop { namespace App { using System.Text; class H { Order o; } } }"),
    ]);
    assert_eq!(p.type_at("K.cs", "type_", "StringBuilder"), None);
    assert_eq!(p.type_at("K.cs", "type_", "Order").as_deref(), Some("Shop.Order"));
    assert_eq!(p.type_at("Hidden.cs", "type_", "Order"), None);
}

#[test]
fn a_shape_needs_every_base_to_be_declared() {
    let p = project(&[
        ("A.cs", "abstract class A : IFace {} class B : A {} interface IFace {} sealed class C : System.Weird {}"),
        ("U.cs", "class U { B b; C c; }"),
    ]);
    let shape = p.facts_at("U.cs", "type_", "B").shape.expect("shape");
    assert_eq!(shape.supertypes.iter().map(|t| t.display()).collect::<Vec<_>>(), ["A"]);
    assert!(!shape.is_abstract && !shape.is_final);
    assert_eq!(p.facts_at("U.cs", "type_", "C").shape, None);
    assert!(p.facts_at("U.cs", "type_", "B").members.is_some());
}

#[test]
fn methods_carry_their_modifiers_and_parameter_passing() {
    let p = project(&[(
        "K.cs",
        "class K { public virtual void M(ref int a, out string b, params object[] c) {} protected internal sealed override string ToString() => \"\"; }\nclass U { K k; }",
    )]);
    let members = p.facts_at("K.cs", "class_declaration", "classK{public*").members.expect("members");
    let m = &members.methods[0];
    assert_eq!(m.accessibility, Some(Accessibility::Public));
    assert_eq!((m.is_virtual, m.is_override, m.is_sealed), (Some(true), Some(false), Some(false)));
    assert!(m.is_varargs);
    assert_eq!(m.parameter_modifiers, [Some(ParameterModifier::Ref), Some(ParameterModifier::Out), Some(ParameterModifier::Params)]);
    let s = &members.methods[1];
    assert_eq!(s.accessibility, Some(Accessibility::ProtectedInternal));
    assert_eq!((s.is_override, s.is_sealed), (Some(true), Some(true)));
    assert_eq!(s.return_type.as_ref().map(TypeRef::display).as_deref(), Some("System.String"));
}

#[test]
fn the_digest_follows_what_other_files_read_and_not_the_bodies() {
    let digest = |files: &[(&str, &str)]| project(files).facts.project_digest();
    let base = digest(&[("A.cs", "class A { int f; void M() { } }")]);
    assert_eq!(base, digest(&[("A.cs", "class A { int f; void M() { var x = 1; } }")]));
    assert_ne!(base, digest(&[("A.cs", "class A { int f; void M() { } void N() { } }")]));
    assert_ne!(base, digest(&[("A.cs", "class A { int f; void M() { } }"), ("G.cs", "global using System;")]));
    assert_ne!(base, digest(&[("A.cs", "class A { long f; void M() { } }")]));
}

#[test]
fn value_in_a_setter_and_a_primary_constructor_parameter_are_not_the_field_of_that_name() {
    let source = "namespace N { class Order {} class K(int amount) { Order value; Order amount2; Order P { set { var x = value; } } void M() { var y = amount; } } }";
    let p = project(&[("K.cs", source)]);
    assert_eq!(p.facts_at_declarator("K.cs", "x"), None);
    assert_eq!(p.facts_at_declarator("K.cs", "y"), None);
}

#[test]
fn a_class_with_a_library_base_has_a_shape_and_members_that_do_not_claim_to_be_complete() {
    let p = project(&[("E.cs", "class MyError : System.Exception {} class Plain {}"), ("U.cs", "class U { MyError e; Plain p; }")]);
    let shape = p.facts_at("U.cs", "type_", "MyError").shape.expect("shape");
    assert_eq!(shape.supertypes.iter().map(TypeRef::display).collect::<Vec<_>>(), ["System.Exception"]);
    let members = p.facts_at("U.cs", "type_", "MyError").members.expect("members");
    let ancestors: Vec<String> = members.ancestors.iter().map(TypeRef::display).collect();
    assert_eq!(ancestors, ["System.Exception", "System.Object", "System.Runtime.Serialization.ISerializable"]);
    assert!(members.inherited_methods.iter().any(|m| m.name == "GetBaseException" && m.return_type.as_ref().is_some_and(|t| t.name == "System.Exception")));
    assert!(members.inherited_fields.iter().any(|f| f.name == "Message"));
    assert!(members.unresolved_methods >= 1, "the table lists only some members of Exception");
    let plain = p.facts_at("U.cs", "type_", "Plain").members.expect("members");
    assert_eq!(plain.unresolved_methods, 0);
}

#[test]
fn the_implicit_usings_of_the_project_bring_library_types_in_and_the_digest_follows_them() {
    let files = [("A.cs", "class A { List<int> l; Dictionary<string, A> d; System.IO.Stream s; Task t; }")];
    let none = project(&files);
    assert_eq!(none.type_at("A.cs", "type_", "List<int>"), None);
    assert_eq!(none.type_at("A.cs", "type_", "System.IO.Stream").as_deref(), Some("System.IO.Stream"));
    let on = project_with(&files, vec![settings(&["net8.0"], true)]);
    let list = on.facts_at("A.cs", "type_", "List<int>").ty.expect("list");
    assert_eq!((list.name.as_str(), list.arguments.len()), ("System.Collections.Generic.List", 1));
    assert_eq!(on.type_at("A.cs", "type_", "Dictionary<string,A>").as_deref(), Some("System.Collections.Generic.Dictionary"));
    assert_eq!(on.type_at("A.cs", "type_", "Task").as_deref(), Some("System.Threading.Tasks.Task"));
    let off = project_with(&files, vec![settings(&["net8.0"], false)]);
    assert_eq!(off.type_at("A.cs", "type_", "List<int>"), None);
    assert_ne!(on.facts.project_digest(), off.facts.project_digest());
    assert_ne!(on.facts.project_digest(), project_with(&files, vec![settings(&["net6.0"], true)]).facts.project_digest());
}

#[test]
fn a_namespace_the_table_lists_in_full_settles_an_inner_using_only_through_net8() {
    let files = [
        ("Models.cs", "namespace Shop { public class Order {} }"),
        ("Inner.cs", "namespace Shop.App { using System.Collections.Generic; class H { Order o; } }"),
        ("Text.cs", "namespace Shop.App { using System.Text; class T { Order o; } }"),
    ];
    let net8 = project_with(&files, vec![settings(&["net8.0"], false)]);
    assert_eq!(net8.type_at("Inner.cs", "type_", "Order").as_deref(), Some("Shop.Order"));
    assert_eq!(net8.type_at("Text.cs", "type_", "Order"), None, "the table does not list System.Text in full");
    let net9 = project_with(&files, vec![settings(&["net9.0"], false)]);
    assert_eq!(net9.type_at("Inner.cs", "type_", "Order"), None);
    assert_eq!(project(&files).type_at("Inner.cs", "type_", "Order"), None);
}

#[test]
fn a_library_type_the_table_lacks_but_a_listed_namespace_has_is_unknown() {
    let files = [("A.cs", "using System.Collections.Generic;\nclass A { PriorityQueue<int, int> q; SortedSet<int> s; }")];
    let p = project_with(&files, vec![settings(&["net8.0"], false)]);
    assert_eq!(p.type_at("A.cs", "type_", "SortedSet<int>"), None);
    assert_eq!(p.type_at("A.cs", "type_", "PriorityQueue<int,int>"), None);
}
