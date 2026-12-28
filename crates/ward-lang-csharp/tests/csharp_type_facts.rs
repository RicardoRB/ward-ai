//! The type facts of small multi-file C# projects.

use std::collections::{BTreeMap, BTreeSet};
use ward_analysis_api::domain::ir::{AnalysisLanguage, SourceUnit, SyntaxNode};
use ward_analysis_api::domain::types::{FactKind, SpanFacts};
use std::sync::Arc;
use ward_lang_csharp::domain::types::{CSharpTypeFacts, ProjectFlag, ProjectFlags, ProjectSettings};
use ward_analysis_api::domain::types::{Accessibility, ConstantValue, ParameterModifier, TypeKind, TypeRef};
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
        flags: ProjectFlags::default().with(ProjectFlag::ImplicitUsings, implicit),
        ..ProjectSettings::default()
    }
}

fn digest_of(facts: &CSharpTypeFacts) -> String {
    ward_analysis_api::domain::port::TypeFacts::project_digest(facts)
}

fn project_with(files: &[(&str, &str)], settings: Vec<ProjectSettings>) -> Project {
    let units: BTreeMap<String, SourceUnit> =
        files.iter().map(|&(path, text)| (path.to_owned(), SourceUnit::new(path, AnalysisLanguage::CSharp, text).expect("unit"))).collect();
    let trees: BTreeMap<String, SyntaxNode> = units.iter().map(|(path, unit)| (path.clone(), ward_analysis_api::domain::port::LanguageFrontend::parse(&CSharpFrontend, unit).tree)).collect();
    let all: Vec<SourceUnit> = units.values().cloned().collect();
    Project { facts: CSharpTypeFacts::of_with(&all, Arc::new(CSharpFrontend), settings, &ward_analysis_api::domain::port::WorkLimit::serial()), trees, units }
}

fn find<'t>(node: &'t SyntaxNode, kind: &str, written: &str) -> Option<&'t SyntaxNode> {
    let own = ward_lang_csharp::domain::syntax::text(node);
    let same = written.strip_suffix('*').map_or(own == written, |prefix| own.starts_with(prefix));
    if node.kind == kind && same {
        return Some(node);
    }
    node.children.iter().find_map(|c| find(c, kind, written))
}

impl Project {
    fn facts_at(&self, file: &str, kind: &str, written: &str) -> SpanFacts {
        let node = find(&self.trees[file], kind, written);
        let span = node.unwrap_or_else(|| panic!("no {kind} {written}")).span;
        let kinds = BTreeSet::from([FactKind::Type, FactKind::Shape, FactKind::Members, FactKind::Call, FactKind::Constant]);
        ward_analysis_api::domain::port::TypeFacts::facts_of(&self.facts, &self.units[file], &[span], &kinds).at(&span).clone()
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
        let span = declarator(&self.trees[file], name)?.span;
        let kinds = BTreeSet::from([FactKind::Type]);
        ward_analysis_api::domain::port::TypeFacts::facts_of(&self.facts, &self.units[file], &[span], &kinds).at(&span).ty.as_ref().map(|t| t.display())
    }
}

fn declarator<'t>(node: &'t SyntaxNode, name: &str) -> Option<&'t SyntaxNode> {
    if node.kind == "local_variable_declarator" && ward_lang_csharp::domain::syntax::name_text(node) == name {
        return Some(node);
    }
    node.children.iter().find_map(|c| declarator(c, name))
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
        ("K.cs", "using System.Diagnostics;\nnamespace Shop.App { class K { Stopwatch b; Order o; } }"),
        ("Hidden.cs", "namespace Shop { namespace App { using System.Diagnostics; class H { Order o; } } }"),
    ]);
    assert_eq!(p.type_at("K.cs", "type_", "Stopwatch"), None);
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
    assert_eq!(m.parameter_names, ["a", "b", "c"]);
    assert_eq!(m.parameter_modifiers, [Some(ParameterModifier::Ref), Some(ParameterModifier::Out), Some(ParameterModifier::Params)]);
    let s = &members.methods[1];
    assert_eq!(s.accessibility, Some(Accessibility::ProtectedInternal));
    assert_eq!((s.is_override, s.is_sealed), (Some(true), Some(true)));
    assert_eq!(s.return_type.as_ref().map(TypeRef::display).as_deref(), Some("System.String"));
}

#[test]
fn the_digest_follows_what_other_files_read_and_not_the_bodies() {
    let digest = |files: &[(&str, &str)]| digest_of(&project(files).facts);
    let base = digest(&[("A.cs", "class A { int f; void M() { } }")]);
    assert_eq!(base, digest(&[("A.cs", "class A { int f; void M() { var x = 1; } }")]));
    assert_ne!(base, digest(&[("A.cs", "class A { int f; void M() { } void N() { } }")]));
    assert_ne!(base, digest(&[("A.cs", "class A { int f; void M() { } }"), ("G.cs", "global using System;")]));
    assert_ne!(base, digest(&[("A.cs", "class A { long f; void M() { } }")]));
    // What a call reads of another file: the parameters, their defaults and the `this` of an extension.
    let calls = digest(&[("A.cs", "static class A { static void M(this string s, int i) { } }")]);
    assert_ne!(calls, digest(&[("A.cs", "static class A { static void M(this string s, long i) { } }")]));
    assert_ne!(calls, digest(&[("A.cs", "static class A { static void M(this string s, int i = 1) { } }")]));
    assert_ne!(calls, digest(&[("A.cs", "static class A { static void M(string s, int i) { } }")]));
}

#[test]
fn value_in_a_setter_and_a_primary_constructor_parameter_are_not_the_field_of_that_name() {
    let source = "namespace N { class Order {} class K(int amount) { string value; Order amount2; Order P { set { var x = value; } } void M() { var y = amount; } } }";
    let p = project(&[("K.cs", source)]);
    assert_eq!(p.facts_at_declarator("K.cs", "x").as_deref(), Some("N.Order"));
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
    assert_ne!(digest_of(&on.facts), digest_of(&off.facts));
    assert_ne!(digest_of(&on.facts), digest_of(&project_with(&files, vec![settings(&["net6.0"], true)]).facts));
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
    let files = [("A.cs", "using System.Collections.Generic;\nclass A { PriorityQueue<int, int> q; Stack<int> s; }")];
    let p = project_with(&files, vec![settings(&["net8.0"], false)]);
    assert_eq!(p.type_at("A.cs", "type_", "Stack<int>"), None);
    assert_eq!(p.type_at("A.cs", "type_", "PriorityQueue<int,int>"), None);
}

fn call(p: &Project, file: &str, written: &str) -> Option<String> {
    let facts = p.facts_at(file, "primary_expression", written);
    facts.call.map(|c| format!("{}.{}", c.declaring_type.map(|t| t.name).unwrap_or_default(), c.name))
}

fn net8() -> Vec<ProjectSettings> {
    vec![settings(&["net8.0"], true)]
}

#[test]
fn a_call_resolves_to_the_only_overload_that_applies_and_gives_its_return_type() {
    let source = "class A { int M(string s) => 1; int M(int i) => 2; string M(object o, int i) => \"\"; static long Twice(long v) => v; void N(A a, string s, object o) { var x = a.M(\"s\"); var y = a.M(1); var z = a.M(o, 2); var w = A.Twice(2); var u = a.M(s.Length); } }";
    let p = project(&[("A.cs", source)]);
    assert_eq!(call(&p, "A.cs", "a.M(\"s\")").as_deref(), Some("A.M"));
    assert_eq!(p.type_at("A.cs", "local_variable_declarator", "x=a.M(\"s\")").as_deref(), Some("System.Int32"));
    assert_eq!(p.type_at("A.cs", "local_variable_declarator", "y=a.M(1)").as_deref(), Some("System.Int32"));
    assert_eq!(p.type_at("A.cs", "local_variable_declarator", "z=a.M(o,2)").as_deref(), Some("System.String"));
    assert_eq!(p.type_at("A.cs", "local_variable_declarator", "w=A.Twice(2)").as_deref(), Some("System.Int64"));
    assert_eq!(p.type_at("A.cs", "local_variable_declarator", "u=a.M(s.Length)").as_deref(), Some("System.Int32"));
}

#[test]
fn a_call_that_two_overloads_can_answer_or_that_passes_by_reference_or_name_is_unknown() {
    let source = "class A { void M(object o) {} void M(A a) {} void K(string s) {} void K(int i) {} void R(ref int i) {} void N(A a, object o, int n) { a.M(o); a.M(a); a.K(null); a.K(i: 1); a.R(ref n); a.Missing(1); unknown.K(1); } }";
    let p = project(&[("A.cs", source)]);
    assert_eq!(call(&p, "A.cs", "a.M(o)").as_deref(), Some("A.M"), "an object is no A: only M(object) applies");
    assert_eq!(call(&p, "A.cs", "a.M(a)").as_deref(), Some("A.M"), "the exact parameter beats the conversion to object");
    for written in ["a.K(null)", "a.K(i:1)", "a.R(refn)", "a.Missing(1)", "unknown.K(1)"] {
        assert_eq!(call(&p, "A.cs", written), None, "{written}");
    }
}

#[test]
fn an_override_hides_the_method_it_overrides_and_an_unqualified_call_reads_the_inherited_ones() {
    let p = project(&[("A.cs", "class B { public virtual int M(int i) => i; protected int Base() => 1; } class D : B { public override int M(int i) => i; void K(D d) { var a = d.M(1); var b = Base(); var c = M(2); } }")]);
    assert_eq!(call(&p, "A.cs", "d.M(1)").as_deref(), Some("D.M"));
    assert_eq!(call(&p, "A.cs", "Base()").as_deref(), Some("B.Base"));
    assert_eq!(call(&p, "A.cs", "M(2)").as_deref(), Some("D.M"));
}

#[test]
fn a_call_of_a_library_method_needs_the_table_to_list_every_overload_for_the_framework() {
    let source = "using System;\nclass A { void N(string s, int n) { var a = s.Contains(\"x\"); var b = s.Substring(n); var c = string.IsNullOrEmpty(s); var d = s.Length; var e = s.Unlisted(1); } }";
    let p = project_with(&[("A.cs", source)], net8());
    assert_eq!(call(&p, "A.cs", "s.Contains(\"x\")").as_deref(), Some("System.String.Contains"));
    assert_eq!(p.type_at("A.cs", "local_variable_declarator", "a=s.Contains(\"x\")").as_deref(), Some("System.Boolean"));
    assert_eq!(call(&p, "A.cs", "s.Substring(n)").as_deref(), Some("System.String.Substring"));
    assert_eq!(call(&p, "A.cs", "string.IsNullOrEmpty(s)").as_deref(), Some("System.String.IsNullOrEmpty"));
    assert_eq!(p.type_at("A.cs", "local_variable_declarator", "d=s.Length").as_deref(), Some("System.Int32"));
    assert_eq!(call(&p, "A.cs", "s.Unlisted(1)"), None);
    let newer = project_with(&[("A.cs", source)], vec![settings(&["net9.0"], true)]);
    assert_eq!(call(&newer, "A.cs", "s.Contains(\"x\")"), None, "a later framework may add overloads");
    assert_eq!(call(&newer, "A.cs", "string.IsNullOrEmpty(s)").as_deref(), Some("System.String.IsNullOrEmpty"), "a single overload stays");
    assert_eq!(call(&project(&[("A.cs", source)]), "A.cs", "s.Contains(\"x\")"), None, "no project file, no framework");
}

#[test]
fn an_overload_only_some_targets_have_is_not_picked_and_an_unknown_standard_is_not_read() {
    let source = "class A { void M(string s) { var a = s.StartsWith('a'); var b = s.EndsWith(\"x\"); } }";
    let one = project_with(&[("A.cs", source)], vec![settings(&["net8.0"], true)]);
    assert_eq!(call(&one, "A.cs", "s.StartsWith('a')").as_deref(), Some("System.String.StartsWith"));
    let many = project_with(&[("A.cs", source)], vec![settings(&["net48", "net8.0"], true)]);
    assert_eq!(call(&many, "A.cs", "s.StartsWith('a')"), None, "the char overload is missing in one target");
    assert_eq!(call(&many, "A.cs", "s.EndsWith(\"x\")").as_deref(), Some("System.String.EndsWith"));
    let standard = project_with(&[("A.cs", source)], vec![settings(&["netstandard2.1"], true)]);
    assert_eq!(call(&standard, "A.cs", "s.EndsWith(\"x\")"), None, "which overloads netstandard2.1 has is not known");
}

#[test]
fn an_extension_method_resolves_through_the_usings_with_the_type_arguments_of_the_receiver() {
    let source = "using System.Collections.Generic;\nusing System.Linq;\nclass A { void N(List<string> l) { var a = l.Any(); var b = l.First(); var c = l.Where(i => true).ToList(); var d = l.Select(i => i); var e = l.Count(); var f = l.Count; } }";
    let p = project_with(&[("A.cs", source)], net8());
    assert_eq!(call(&p, "A.cs", "l.Any()").as_deref(), Some("System.Linq.Enumerable.Any"));
    assert_eq!(p.type_at("A.cs", "local_variable_declarator", "b=l.First()").as_deref(), Some("System.String"));
    let list = p.facts_at("A.cs", "local_variable_declarator", "c=l.Where(i=>true).ToList()").ty.expect("list");
    assert_eq!((list.name.as_str(), list.arguments[0].name.as_str()), ("System.Collections.Generic.List", "System.String"));
    assert_eq!(call(&p, "A.cs", "l.Select(i=>i)").as_deref(), Some("System.Linq.Enumerable.Select"));
    assert_eq!(p.type_at("A.cs", "local_variable_declarator", "d=l.Select(i=>i)"), None, "the result type needs the lambda body");
    assert_eq!(call(&p, "A.cs", "l.Count()").as_deref(), Some("System.Linq.Enumerable.Count"), "the Count property is not a delegate");
    assert_eq!(p.type_at("A.cs", "local_variable_declarator", "f=l.Count").as_deref(), Some("System.Int32"));
    let unknown = source.replace("using System.Linq;", "using System.Linq;\nusing Some.Unknown.Library;");
    assert_eq!(call(&project_with(&[("A.cs", &unknown)], net8()), "A.cs", "l.Any()"), None, "an unknown namespace may add extension methods");
    let without = source.replace("using System.Linq;", "");
    assert_eq!(call(&project_with(&[("A.cs", &without)], vec![settings(&["net8.0"], false)]), "A.cs", "l.Any()"), None, "System.Linq is not in scope");
}

#[test]
fn a_class_receiver_is_decided_by_its_own_members_and_not_by_the_interfaces_it_implements() {
    let source = "using System.Collections.Generic;\nclass A { void N(List<string> l, IList<string> i, string s) { l.Add(s); i.Add(s); } }";
    let p = project_with(&[("A.cs", source)], net8());
    assert_eq!(call(&p, "A.cs", "l.Add(s)").as_deref(), Some("System.Collections.Generic.List.Add"), "IList.Add(object) is not a rival of List<T>.Add");
    assert_eq!(call(&p, "A.cs", "i.Add(s)").as_deref(), Some("System.Collections.Generic.ICollection.Add"), "an interface receiver still reads the interfaces");
}

#[test]
fn an_extension_method_of_the_project_and_a_generic_property_type_resolve() {
    let files = [
        ("Ext.cs", "namespace Util { public static class StringExt { public static int Words(this string s) => 1; public static int Words(this string s, char c) => 2; } }"),
        ("A.cs", "using Util;\nusing System.Threading.Tasks;\nclass A { void N(string s, Task<int> t) { var a = s.Words(); var b = s.Words(','); var c = t.Result; } }"),
    ];
    let p = project_with(&files, net8());
    assert_eq!(call(&p, "A.cs", "s.Words()").as_deref(), Some("Util.StringExt.Words"));
    assert_eq!(p.type_at("A.cs", "local_variable_declarator", "b=s.Words(',')").as_deref(), Some("System.Int32"));
    assert_eq!(p.type_at("A.cs", "local_variable_declarator", "c=t.Result").as_deref(), Some("System.Int32"));
}

#[test]
fn a_conversion_operator_keeps_a_call_from_being_ruled_out() {
    let files = [(
        "A.cs",
        "class Target {} class Other {} class Sub : Target {} struct Money { public static implicit operator Target(Money m) => null; }\nclass P { void F(Target t) {} void F(Other o) {} void G(Money m, Sub s) { F(m); F(s); } }",
    )];
    let p = project(&files);
    assert_eq!(call(&p, "A.cs", "F(m)"), None, "Money may convert to either");
    assert_eq!(call(&p, "A.cs", "F(s)").as_deref(), Some("P.F"));
}

fn locals(p: &Project, names: &[(&str, Option<&str>)]) {
    for (name, expected) in names {
        assert_eq!(p.facts_at_declarator("K.cs", name).as_deref(), *expected, "{name}");
    }
}

const LITERALS: &str = "class K { void M(object x, int a) { var s = $\"a{a}\"; var n = 0x1F; var l = 5L; var f = 1.5f; var d = 2.0; var m = 3m; var u = 7u; var ul = 7UL; var big = 4294967296; var c = 'c'; var b = true; var z = null; var str = @\"raw\"; var bin = 0b101; var dd = default; } }";

#[test]
fn every_literal_form_has_its_specification_type_and_null_has_none() {
    let p = project(&[("K.cs", LITERALS)]);
    locals(
        &p,
        &[
            ("s", Some("System.String")),
            ("n", Some("System.Int32")),
            ("l", Some("System.Int64")),
            ("f", Some("System.Single")),
            ("d", Some("System.Double")),
            ("m", Some("System.Decimal")),
            ("u", Some("System.UInt32")),
            ("ul", Some("System.UInt64")),
            ("big", Some("System.Int64")),
            ("c", Some("System.Char")),
            ("b", Some("System.Boolean")),
            ("z", None),
            ("str", Some("System.String")),
            ("bin", Some("System.Int32")),
            ("dd", None),
        ],
    );
    assert_eq!(p.type_at("K.cs", "literal", "0x1F").as_deref(), Some("System.Int32"));
}

#[test]
fn casts_as_typeof_nameof_default_and_the_conditional_give_the_type_they_name() {
    let source = "namespace N { class O {} class K { void M(object x, int a, bool k) { var cast = (O)x; var asx = x as O; var ty = typeof(int); var nm = nameof(a); var df = default(O); var same = k ? 1 : 2; var mixed = k ? 1 : 2L; var par = (a); var nul = x as int?; } } }";
    let p = project(&[("K.cs", source)]);
    locals(
        &p,
        &[
            ("cast", Some("N.O")),
            ("asx", Some("N.O")),
            ("ty", Some("System.Type")),
            ("nm", Some("System.String")),
            ("df", Some("N.O")),
            ("same", Some("System.Int32")),
            ("mixed", None),
            ("par", Some("System.Int32")),
            ("nul", Some("System.Nullable")),
        ],
    );
}

#[test]
fn operators_follow_the_numeric_promotions_and_string_concatenation_needs_known_operands() {
    let source = "class K { string name; void M(int a, long b, byte c, double d, string s, object o, bool k, uint u) { var sum = a + 2; var wide = b * 2; var small = c + c; var real = a / d; var cat = s + a; var cat2 = \"x\" + s; var cmp = a < b; var eq = s == \"q\"; var logic = k && a > 1; var neg = -a; var not = !k; var bit = a & 3; var shl = b << 2; var tester = o is string; var u2 = u + 1; var unknown = s + missing; var sub = u - a; var negu = -u; } }";
    let p = project(&[("K.cs", source)]);
    locals(
        &p,
        &[
            ("sum", Some("System.Int32")),
            ("wide", Some("System.Int64")),
            ("small", Some("System.Int32")),
            ("real", Some("System.Double")),
            ("cat", Some("System.String")),
            ("cat2", Some("System.String")),
            ("cmp", Some("System.Boolean")),
            ("eq", Some("System.Boolean")),
            ("logic", Some("System.Boolean")),
            ("neg", Some("System.Int32")),
            ("not", Some("System.Boolean")),
            ("bit", Some("System.Int32")),
            ("shl", Some("System.Int64")),
            ("tester", Some("System.Boolean")),
            ("u2", None),
            ("unknown", None),
            ("sub", None),
            ("negu", None),
        ],
    );
}

#[test]
fn an_enum_combined_with_itself_keeps_its_type_and_await_gives_the_result_of_a_task() {
    let source = "using System.Threading.Tasks;\nnamespace N { enum F { A = 1, B = 2 } class K { Task<string> Name() => null; Task Done() => null; ValueTask<int> Count() => default; async Task M() { var both = F.A | F.B; var n = await Name(); var c = await Count(); var d = await Done(); } } }";
    let p = project_with(&[("K.cs", source)], net8());
    locals(&p, &[("n", Some("System.String")), ("c", Some("System.Int32")), ("d", None), ("both", Some("N.F"))]);
}

#[test]
fn a_call_resolves_when_its_arguments_are_expressions_with_types_and_a_constant_int_is_not_held_to_int() {
    let source = "class A { int Byte(byte b) => 1; int Text(string s) => 2; int Text(int i) => 3; void N(A a, int n) { var one = a.Byte(1 + 2); var onet = a.Text(1 + 2); var two = a.Text(\"x\" + n); var three = a.Text((string)null); var four = a.Text(n * 2); var five = a.Text($\"{n}\"); } }";
    let p = project(&[("K.cs", source)]);
    assert_eq!(call(&p, "K.cs", "a.Byte(1+2)"), None, "whether a constant fits a byte depends on its value");
    assert_eq!(call(&p, "K.cs", "a.Text(1+2)").as_deref(), Some("A.Text"));
    assert_eq!(call(&p, "K.cs", "a.Text(\"x\"+n)").as_deref(), Some("A.Text"));
    assert_eq!(call(&p, "K.cs", "a.Text((string)null)").as_deref(), Some("A.Text"));
    assert_eq!(call(&p, "K.cs", "a.Text(n*2)").as_deref(), Some("A.Text"));
    locals(&p, &[("five", Some("System.Int32"))]);
    assert_eq!(p.type_at("K.cs", "local_variable_declarator", "four=a.Text(n*2)").as_deref(), Some("System.Int32"));
    assert_eq!(p.type_at("K.cs", "local_variable_declarator", "two=a.Text(\"x\"+n)").as_deref(), Some("System.Int32"));
}

fn constant_at(p: &Project, file: &str, kind: &str, written: &str) -> Option<ConstantValue> {
    p.facts_at(file, kind, written).constant
}

#[test]
fn a_literal_a_constant_name_and_a_concatenation_of_constants_have_a_value() {
    let source = "class K { const string Head = \"SELECT \"; const string Table = Head + \"* FROM t\"; const int Size = 2 * 8; const double Ratio = 3; const long Big = -Size; string field = \"v\";\n void M(string arg) { const string local = \"q\" + Head; var a = Table; var b = local; var c = Head + arg; var d = field; var e = Size - 1; var f = Ratio; var g = (Size); var h = true; } }";
    let p = project(&[("K.cs", source)]);
    let text = |s: &str| Some(ConstantValue::Text(s.to_owned()));
    assert_eq!(constant_at(&p, "K.cs", "literal", "\"SELECT \""), text("SELECT "));
    assert_eq!(constant_at(&p, "K.cs", "simple_name", "Table"), text("SELECT * FROM t"));
    assert_eq!(constant_at(&p, "K.cs", "simple_name", "local"), text("qSELECT "));
    assert_eq!(constant_at(&p, "K.cs", "simple_name", "Size"), Some(ConstantValue::Long(16)));
    assert_eq!(constant_at(&p, "K.cs", "simple_name", "Ratio"), Some(ConstantValue::Double(3.0)));
    assert_eq!(constant_at(&p, "K.cs", "unary_expression", "-Size"), Some(ConstantValue::Long(-16)));
    assert_eq!(constant_at(&p, "K.cs", "shift_expression", "Size-1"), Some(ConstantValue::Long(15)));
    assert_eq!(constant_at(&p, "K.cs", "parenthesized_expression", "(Size)"), Some(ConstantValue::Long(16)));
    assert_eq!(constant_at(&p, "K.cs", "literal", "true"), Some(ConstantValue::Bool(true)));
    assert_eq!(constant_at(&p, "K.cs", "shift_expression", "Head+arg"), None, "a parameter is no constant");
    assert_eq!(constant_at(&p, "K.cs", "simple_name", "field"), None, "a field that is not const is no constant");
    assert_eq!(constant_at(&p, "K.cs", "constant_declarator", "Size=2*8"), Some(ConstantValue::Long(16)));
}

#[test]
fn a_constant_of_another_file_has_its_value_and_a_shadowing_name_has_none() {
    let files = [
        ("Keys.cs", "namespace App { public static class Keys { public const string Prefix = \"k:\"; public const int Max = 3; public static readonly string Live = \"x\"; } }"),
        ("Use.cs", "using App;\nnamespace Other { class U : Base { const string Own = Keys.Prefix + \"a\"; void M(int Max) { var a = Keys.Prefix; var b = Keys.Live; var c = Own; var d = Max; var e = Inherited; var f = Missing.X; } } class Base { protected const string Inherited = \"i\"; } }"),
    ];
    let p = project(&files);
    let key = |written: &str| constant_at(&p, "Use.cs", "primary_expression", written);
    assert_eq!(key("Keys.Prefix"), Some(ConstantValue::Text("k:".to_owned())));
    assert_eq!(key("Keys.Live"), None);
    assert_eq!(key("Missing.X"), None);
    assert_eq!(constant_at(&p, "Use.cs", "simple_name", "Own"), Some(ConstantValue::Text("k:a".to_owned())));
    assert_eq!(constant_at(&p, "Use.cs", "simple_name", "Max"), None);
    assert_eq!(constant_at(&p, "Use.cs", "simple_name", "Inherited"), Some(ConstantValue::Text("i".to_owned())));
}

#[test]
fn a_constant_name_that_a_base_outside_the_project_could_hide_is_unknown() {
    let source = "class K : External { const string A = \"a\"; void M() { var x = B; var y = A; var z = Foreign; } const string B = \"b\"; }";
    let p = project(&[("K.cs", source)]);
    assert_eq!(constant_at(&p, "K.cs", "simple_name", "A"), Some(ConstantValue::Text("a".to_owned())), "the type's own constant wins over anything inherited");
    assert_eq!(constant_at(&p, "K.cs", "simple_name", "B"), Some(ConstantValue::Text("b".to_owned())));
    assert_eq!(constant_at(&p, "K.cs", "simple_name", "Foreign"), None);
}

#[test]
fn an_int_constant_passed_to_a_call_is_not_held_to_int() {
    let source = "class A { const int Two = 2; int Byte(byte b) => 1; int Text(string s) => 2; int Text(int i) => 3; void N(A a) { a.Byte(Two); a.Text(Two); } }";
    let p = project(&[("K.cs", source)]);
    assert_eq!(call(&p, "K.cs", "a.Byte(Two)"), None);
    assert_eq!(call(&p, "K.cs", "a.Text(Two)").as_deref(), Some("A.Text"));
}

#[test]
fn the_digest_follows_a_constant_another_file_reads() {
    let a = project(&[("Keys.cs", "class Keys { public const string Prefix = \"a\"; }"), ("Use.cs", "class U { string s = Keys.Prefix; }")]);
    let b = project(&[("Keys.cs", "class Keys { public const string Prefix = \"b\"; }"), ("Use.cs", "class U { string s = Keys.Prefix; }")]);
    let c = project(&[("Keys.cs", "class Keys { public const string Prefix = \"a\"; }"), ("Use.cs", "class U { string s = \"changed\"; }")]);
    assert_ne!(digest_of(&a.facts), digest_of(&b.facts));
    assert_eq!(digest_of(&a.facts), digest_of(&c.facts));
}

fn named(name: &str) -> TypeRef {
    TypeRef::of(name).expect("name")
}

fn generic(name: &str, arguments: &[&str]) -> TypeRef {
    TypeRef { arguments: arguments.iter().map(|a| named(a)).collect(), ..named(name) }
}

fn converts(p: &Project, from: &TypeRef, to: &TypeRef) -> Option<bool> {
    ward_analysis_api::domain::port::TypeFacts::reference_conversion(&p.facts, from, to)
}

const HIERARCHY: &str = "namespace N { interface IA {} interface IB : IA {} class Root {} class Mid : Root, IB {} class Leaf : Mid {} sealed class Other {} struct S : IA {} class Cut : External {} }";

#[test]
fn the_base_class_and_the_kind_of_each_ancestor_are_given() {
    let p = project(&[("H.cs", HIERARCHY)]);
    let members = |written: &str| p.facts_at("H.cs", "class_declaration", written).members.expect("members");
    let leaf = members("classLeaf:Mid{}");
    assert_eq!(leaf.base_class.as_ref().map(|t| t.name.as_str()), Some("N.Mid"));
    let kinds: Vec<_> = leaf.ancestors.iter().zip(&leaf.ancestor_kinds).map(|(t, k)| (t.name.clone(), *k)).collect();
    assert!(kinds.contains(&("N.IA".to_owned(), TypeKind::Interface)) && kinds.contains(&("N.Root".to_owned(), TypeKind::Class)), "{kinds:?}");
    assert_eq!(leaf.ancestors.len(), leaf.ancestor_kinds.len());
    assert_eq!(members("classRoot{}").base_class.as_ref().map(|t| t.name.as_str()), Some("System.Object"));
    assert_eq!(members("classMid:Root,IB{}").base_class.as_ref().map(|t| t.name.as_str()), Some("N.Root"));
    let interface = p.facts_at("H.cs", "interface_declaration", "interfaceIB:IA{}").members.expect("members");
    assert_eq!(interface.base_class, None);
    assert!(p.facts_at("H.cs", "class_declaration", "classCut:External{}").members.is_none(), "an unknown base hides the chain");
}

#[test]
fn an_implicit_reference_conversion_is_decided_only_when_every_type_on_the_way_is_known() {
    let p = project_with(&[("H.cs", HIERARCHY)], net8());
    let leaf = named("N.Leaf");
    assert_eq!(converts(&p, &leaf, &named("N.Root")), Some(true));
    assert_eq!(converts(&p, &leaf, &named("N.IA")), Some(true), "through the interface of a base");
    assert_eq!(converts(&p, &leaf, &named("System.Object")), Some(true));
    assert_eq!(converts(&p, &leaf, &leaf), Some(true));
    assert_eq!(converts(&p, &named("N.Root"), &leaf), Some(false), "a downcast is not implicit");
    assert_eq!(converts(&p, &leaf, &named("N.Other")), Some(false));
    assert_eq!(converts(&p, &named("N.S"), &named("N.IA")), Some(false), "boxing is no reference conversion");
    assert_eq!(converts(&p, &named("N.Leaf"), &named("N.Cut")), Some(false));
    assert_eq!(converts(&p, &named("N.Cut"), &named("N.Root")), None, "the base of Cut is not declared");
    assert_eq!(converts(&p, &leaf, &named("N.Missing")), None);
    assert_eq!(converts(&p, &generic("System.Collections.Generic.List", &["N.Leaf"]), &generic("System.Collections.Generic.IEnumerable", &["N.Root"])), None, "the variance of the argument is not read");
    assert_eq!(converts(&p, &generic("System.Collections.Generic.List", &["N.Leaf"]), &generic("System.Collections.Generic.IEnumerable", &["N.Leaf"])), Some(true));
    let array = TypeRef { array_depth: 1, ..leaf.clone() };
    assert_eq!(converts(&p, &array, &named("N.Root")), None);
}

#[test]
fn a_resolved_call_names_its_parameters_and_a_library_call_does_not() {
    let source = "using System.Collections.Generic;\nclass A { int Own(int count, string label) => 1; void N(A a, List<int> list) { a.Own(1, \"x\"); list.Add(2); } }";
    let p = project_with(&[("K.cs", source)], net8());
    let own = p.facts_at("K.cs", "primary_expression", "a.Own(1,\"x\")").call.expect("call");
    assert_eq!(own.parameter_names, ["count", "label"]);
    let add = p.facts_at("K.cs", "primary_expression", "list.Add(2)").call.expect("call");
    assert!(add.parameter_names.is_empty(), "the library table has no parameter names");
}

#[test]
fn a_file_sees_the_properties_of_the_project_that_builds_it_and_the_digest_follows_them() {
    let build = |nullable: &str| {
        let mut app = settings(&["net8.0"], true);
        app.directory = "src/App".to_owned();
        app.lang_version = Some("12".to_owned());
        app.nullable = Some(nullable.to_owned());
        app.root_namespace = Some("Acme.App".to_owned());
        app.output_type = Some("Exe".to_owned());
        project_with(&[("src/App/P.cs", "class P {}"), ("tools/T.cs", "class T {}")], vec![app])
    };
    let enabled = build("enable");
    let found = ward_analysis_api::domain::port::TypeFacts::project_properties(&enabled.facts, &enabled.units["src/App/P.cs"]).expect("the project of the file");
    assert_eq!(found.target_frameworks, ["net8.0"]);
    assert_eq!((found.lang_version.as_deref(), found.nullable.as_deref(), found.root_namespace.as_deref(), found.output_type.as_deref()), (Some("12"), Some("enable"), Some("Acme.App"), Some("Exe")));
    assert_eq!(ward_analysis_api::domain::port::TypeFacts::project_properties(&enabled.facts, &enabled.units["tools/T.cs"]), None, "a file outside every project has none");
    assert_ne!(digest_of(&enabled.facts), digest_of(&build("disable").facts));
}

const DECLARED: &str = "namespace N {\n\
public class Report { public bool? Anchored { get; init; } public bool Plain { get; set; } public Dictionary<string, int> Map { get; } = new(); }\n\
public record Listing(string Name, IReadOnlyList<string> Keys);\n\
public struct Pair { public List<int> Items { get; set; } }\n\
public interface IShelf { IList<string> Names { get; } }\n\
public enum Mode { A, B }\n\
public class K { void M(Report report, Listing listing, Pair pair, IShelf shelf, byte[] buffer, Mode mode) {\n\
 var a = report.Anchored; var b = report.Plain; var c = listing.Keys; var d = listing.Name; var e = pair.Items; var f = shelf.Names;\n\
 List<string> calls = new(); ReadOnlySpan<byte> line = buffer; var g = report.Map; var h = report.Map.Keys; var i = mode; var j = Mode.A; var k = new Listing(\"a\", null).Keys;\n\
} } }";

#[test]
fn declared_properties_and_positional_parameters_give_their_types() {
    let p = project_with(&[("K.cs", DECLARED)], net8());
    for (name, expected) in [
        ("a", Some("System.Nullable")),
        ("b", Some("System.Boolean")),
        ("c", Some("System.Collections.Generic.IReadOnlyList")),
        ("d", Some("System.String")),
        ("e", Some("System.Collections.Generic.List")),
        ("f", Some("System.Collections.Generic.IList")),
        ("calls", Some("System.Collections.Generic.List")),
        ("line", Some("System.ReadOnlySpan")),
        ("g", Some("System.Collections.Generic.Dictionary")),
        ("h", None),
        ("i", Some("N.Mode")),
        ("k", Some("System.Collections.Generic.IReadOnlyList")),
    ] {
        assert_eq!(p.facts_at_declarator("K.cs", name).as_deref(), expected, "{name}");
    }
}

#[test]
fn the_digest_follows_the_property_and_positional_parameter_types_other_files_read() {
    let digest = |text: &str| digest_of(&project_with(&[("K.cs", text)], net8()).facts);
    let base = digest("record Listing(string Name, IReadOnlyList<string> Keys); class R { public bool? Anchored { get; init; } } struct P { public List<int> Items { get; } } interface I { IList<string> Names { get; } }");
    assert_eq!(base, digest("record Listing(string Name, IReadOnlyList<string> Keys); class R { public bool? Anchored { get; init; } } struct P { public List<int> Items { get; } } interface I { IList<string> Names { get; } }"));
    assert_ne!(base, digest("record Listing(string Name, List<string> Keys); class R { public bool? Anchored { get; init; } } struct P { public List<int> Items { get; } } interface I { IList<string> Names { get; } }"));
    assert_ne!(base, digest("record Listing(string Name, IReadOnlyList<string> Keys); class R { public bool Anchored { get; init; } } struct P { public List<int> Items { get; } } interface I { IList<string> Names { get; } }"));
    assert_ne!(base, digest("record Listing(string Name, IReadOnlyList<string> Keys); class R { public bool? Anchored { get; init; } } struct P { public int[] Items { get; } } interface I { IList<string> Names { get; } }"));
    assert_ne!(base, digest("record Listing(string Name, IReadOnlyList<string> Keys); class R { public bool? Anchored { get; init; } } struct P { public List<int> Items { get; } } interface I { List<string> Names { get; } }"));
}

#[test]
fn a_type_of_an_unresolved_package_and_a_property_typed_by_one_stay_unknown() {
    let p = project_with(&[("K.cs", "class R { public Missing.Package.Thing Thing { get; } public Unknown Other { get; } void M(R r) { var a = r.Thing; var b = r.Other; var c = r.Thing.Value; } }")], net8());
    for name in ["a", "b", "c"] {
        assert_eq!(p.facts_at_declarator("K.cs", name), None, "{name}");
    }
}

#[test]
fn a_nullable_value_type_differs_from_the_plain_one_and_sorted_dictionaries_are_library_types() {
    let p = project_with(&[("K.cs", "class R { public bool? Maybe { get; } public bool Sure { get; } SortedDictionary<int, string> d; SortedList<int, string> l; void M(R r) { var a = r.Maybe; var b = r.Sure; var c = d; var e = l; } }")], net8());
    assert_eq!(p.facts_at_declarator("K.cs", "a").as_deref(), Some("System.Nullable"));
    assert_eq!(p.facts_at_declarator("K.cs", "b").as_deref(), Some("System.Boolean"));
    assert_eq!(p.facts_at_declarator("K.cs", "c").as_deref(), Some("System.Collections.Generic.SortedDictionary"));
    assert_eq!(p.facts_at_declarator("K.cs", "e").as_deref(), Some("System.Collections.Generic.SortedList"));
}

const STATICS: &str = "namespace N { enum Mode { A, B } class Opts { public static bool On = true; public const int Max = 3; public static bool? Maybe; public bool Inst; public static Mode Current { get; set; } public static class Inner { public static string Name; } } }";
const STATIC_USE: &str = "namespace N { class K { void M(string s) { var on = Opts.On; var max = Opts.Max; var maybe = Opts.Maybe; var inst = Opts.Inst; var mode = Mode.A; var cur = Opts.Current; var nested = Opts.Inner.Name; var empty = string.Empty; var chk = string.IsNullOrEmpty(s); var chk2 = String.IsNullOrWhiteSpace(s); var cmp = Opts.On == false; } } }";

#[test]
fn a_static_member_read_through_a_type_name_has_the_type_of_the_member() {
    let p = project_with(&[("Opts.cs", STATICS), ("K.cs", STATIC_USE)], net8());
    locals(
        &p,
        &[
            ("on", Some("System.Boolean")),
            ("max", Some("System.Int32")),
            ("maybe", Some("System.Nullable")),
            ("inst", None),
            ("mode", Some("N.Mode")),
            ("cur", Some("N.Mode")),
            ("nested", Some("System.String")),
            ("chk", Some("System.Boolean")),
            ("chk2", Some("System.Boolean")),
            ("cmp", Some("System.Boolean")),
        ],
    );
}

#[test]
fn a_local_or_parameter_named_like_a_type_shadows_it() {
    let source = "namespace N { class Local { public bool? On; } class K { void M(Local Opts) { var a = Opts.On; } void P() { var Opts = new Local(); var b = Opts.On; } } }";
    let p = project_with(&[("Opts.cs", STATICS), ("K.cs", source)], net8());
    locals(&p, &[("a", Some("System.Nullable")), ("b", Some("System.Nullable"))]);
}

#[test]
fn a_member_of_an_unknown_type_through_its_name_is_unknown() {
    let source = "namespace N { class K { void M() { var a = Missing.On; var b = Opts.Nothing; } } }";
    let p = project_with(&[("Opts.cs", STATICS), ("K.cs", source)], net8());
    locals(&p, &[("a", None), ("b", None)]);
}

#[test]
fn the_digest_follows_the_type_of_a_static_member_another_file_reads() {
    let digest = |text: &str| digest_of(&project_with(&[("O.cs", text)], net8()).facts);
    let base = digest("class O { public static bool On = true; public const int Max = 3; }");
    assert_eq!(base, digest("class O { public static bool On = true; public const int Max = 3; }"));
    assert_ne!(base, digest("class O { public static bool? On = true; public const int Max = 3; }"));
    assert_ne!(base, digest("class O { public bool On = true; public const int Max = 3; }"));
}

#[test]
fn first_of_a_generic_collection_has_the_element_type() {
    let source = "using System.Collections.Generic; using System.Linq; class K { void M(IList<string> messages) { var f = messages.First(); } }";
    let p = project_with(&[("K.cs", source)], net8());
    locals(&p, &[("f", Some("System.String"))]);
}

#[test]
fn the_facts_count_what_the_project_declares_and_know_nothing_before_it() {
    assert_eq!(CSharpTypeFacts::new().holds(), None);
    let held = project(&[
        ("A.cs", "namespace N { partial class A { } class B : Missing { } }"),
        ("B.cs", "namespace N { partial class A { } interface I { } }"),
    ])
    .facts
    .holds()
    .expect("the facts know the project");
    assert_eq!((held.files, held.types, held.parts, held.unresolved_bases), (2, 3, 4, 1));
    assert_eq!((held.resolved_references, held.unresolved_references), (0, 1), "the base that no declaration answers");
    let written = project(&[("A.cs", "namespace N { class A { int size; A next; Gone lost; T Pick<T>(T item) => item; } }")]).facts.holds().expect("known");
    assert_eq!((written.resolved_references, written.unresolved_references), (4, 1));
}

#[test]
fn the_known_library_types_do_not_grow_with_the_types_the_project_declares() {
    let counts = |files: &[(&str, &str)]| project(files).facts.holds().expect("the facts know the project");
    let small = counts(&[("A.cs", "class A { }")]);
    let large = counts(&[("A.cs", "class A { } class B { }"), ("C.cs", "class C { }")]);
    assert_eq!((small.files, small.types), (1, 1));
    assert_eq!((large.files, large.types), (2, 3));
    assert!(small.library_types > 0);
    assert_eq!(small.library_types, large.library_types);
}

const ELEMENTS: &str = "using System; using System.Collections.Generic; using System.Linq; using System.Reflection; namespace N { class Rec { public string Message; } class Bag : List<string> { } class K { string P { get { var g = value; return null; } set { var s = value; } } void M(IList<string> list, Dictionary<string, Rec> map, string[][] grid, Type t, string[] many, Bag bag) { var a = list[0]; var b = map[\"k\"].Message; var c = grid[1]; var d = grid[1][2]; var e = bag[0]; var r = list[1..]; var l = list.Where(w => w.Trim() != \"\"); try { } catch (InvalidOperationException ex) { var m = ex.Message; } foreach (var item in many) { var f = item; } foreach (MethodInfo mi in t.GetMethods()) { var n = mi.Name; } foreach (var each in bag) { var h = each; } } void Twice(string[] words, int[] counts) { foreach (var x in words) { var u = x; } foreach (var x in counts) { var v = x; } } }}";

#[test]
fn an_indexer_a_foreach_variable_a_catch_variable_and_value_in_a_setter_have_the_type_the_library_gives_them() {
    let p = project_with(&[("K.cs", ELEMENTS)], net8());
    locals(
        &p,
        &[
            ("a", Some("System.String")),
            ("b", Some("System.String")),
            ("c", Some("System.String[]")),
            ("d", Some("System.String")),
            ("m", Some("System.String")),
            ("f", Some("System.String")),
            ("n", Some("System.String")),
            ("s", Some("System.String")),
            // `value` of a getter is no setter value; a type the project declares indexes as it likes; a range slices.
            ("g", None),
            ("e", None),
            ("r", None),
            ("h", None),
            // The one name is a string in one loop and an int in the other.
            ("u", None),
            ("v", None),
        ],
    );
    assert_eq!(p.type_at("K.cs", "primary_expression", "w.Trim()").as_deref(), Some("System.String"));
}

#[test]
fn an_array_returned_without_flags_by_the_library_table_is_an_array() {
    let source = "using System; using System.Reflection; using System.Security.Cryptography; class K { void M(Type t, SHA256 h, byte[] data) { var all = t.GetMethods(); var hash = h.ComputeHash(data); } }";
    let p = project_with(&[("K.cs", source)], net8());
    locals(&p, &[("all", Some("System.Reflection.MethodInfo[]")), ("hash", Some("System.Byte[]"))]);
}

#[test]
fn a_value_of_every_string_shaped_form_is_a_string() {
    let source = "using System;\nusing static Names;\nstatic class Names { public static string Root = \"r\"; public static string Make() => \"m\"; }\nrecord Item((string Left, string Right) Pair);\nclass K { void M(Item item, object o, string p, string? q, string[] args) { var a = Root; var b = Make(); var c = q!; var d = q ?? \"\"; var e = args.Length switch { 0 => \"a\", _ => p }; var f = p[1..]; var g = item.Pair.Left; var h = item.Pair.Item2; var t = (p, o); var i = t.p; var (j, k) = item.Pair; var l = j; var m = args.FirstOrDefault(); var n = string.Format(\"{0}\", p); var r = 1.ToString(); if (o is string s) { var u = s; } } }";
    let p = project_with(&[("K.cs", source)], net8());
    let expected: Vec<(&str, Option<&str>)> = ["a", "b", "c", "d", "e", "f", "g", "h", "i", "l", "m", "n", "r", "u"].iter().map(|name| (*name, Some("System.String"))).collect();
    locals(&p, &expected);
}

#[test]
fn generic_overloads_that_return_one_concrete_type_give_it_even_when_the_call_binds_to_neither_for_sure() {
    let source = "class Label {} class K { static Label Name<T>(T value) => new Label(); static Label Name<T>(string prefix) => new Label(); void M() { var n = Name(Missing); } }";
    let p = project(&[("K.cs", source)]);
    locals(&p, &[("n", Some("Label"))]);
}

#[test]
fn an_out_var_has_the_type_the_overloads_of_that_arity_agree_on() {
    let source = "class K { bool Find(string key, out int v) { v = 0; return true; } bool Find(int key, out int v) { v = 0; return true; } bool Read(string key, out int v) { v = 0; return true; } bool Read(int key, out long v) { v = 0; return true; } void M() { if (Find(Missing, out var found)) { var a = found; } if (Read(Missing, out var read)) { var b = read; } } }";
    let p = project(&[("K.cs", source)]);
    locals(&p, &[("a", Some("System.Int32")), ("b", None)]);
}

#[test]
fn an_out_var_of_an_unqualified_call_has_the_type_of_the_parameter_of_the_enclosing_method() {
    let source = "class K { bool TryCount(string key, out int count) { count = 0; return true; } void M(string key) { if (TryCount(key, out var c)) { var a = c; } } }";
    let p = project(&[("K.cs", source)]);
    locals(&p, &[("a", Some("System.Int32"))]);
}

#[test]
fn an_out_argument_declared_with_a_type_gives_that_type_to_the_later_uses_of_the_name() {
    let source = "class K { static void Fill(out string text) { text = \"\"; } void M() { Fill(out string s); var a = s; } }";
    let p = project(&[("K.cs", source)]);
    locals(&p, &[("a", Some("System.String"))]);
}

#[test]
fn raising_a_static_event_through_the_type_name_is_not_a_call_of_an_extension_method() {
    let source = "namespace N { class Job { public static event System.Action Run; static void Start() { Job.Run(); } } static class JobRunner { public static void Run(this Job job) {} } }";
    let p = project(&[("K.cs", source)]);
    assert_eq!(call(&p, "K.cs", "Job.Run()"), None);
}

#[test]
fn a_member_read_through_a_field_that_using_static_imports_is_a_value_and_not_a_type_name() {
    let p = project(&[
        ("Defaults.cs", "class Settings { public int Level; } static class Defaults { public static Settings Log; }"),
        ("K.cs", "using static Defaults;\nclass K { void M() { var a = Log.Level; } }"),
    ]);
    locals(&p, &[("a", Some("System.Int32"))]);
}

#[test]
fn a_pointer_member_access_on_an_imported_name_is_not_the_collection_the_enclosing_class_inherits() {
    let p = project(&[
        ("Native.cs", "public unsafe static class Native { public struct Table { public bool Contains(int key) => true; } public static Table* Keys; }"),
        ("K.cs", "using static Native;\nunsafe class K { bool M() { return Keys->Contains(1); } }"),
    ]);
    assert!(p.facts_at("K.cs", "simple_name", "Keys").members.is_none());
}

/// Parses C#, counting the files it parses.
#[derive(Default)]
struct Counting {
    parses: std::sync::atomic::AtomicUsize,
}

impl ward_analysis_api::domain::port::LanguageFrontend for Counting {
    fn parse(&self, unit: &SourceUnit) -> ward_analysis_api::domain::port::ParseResult {
        self.parses.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        ward_analysis_api::domain::port::LanguageFrontend::parse(&CSharpFrontend, unit)
    }
}

#[test]
fn the_facts_of_a_file_are_built_once_in_a_row_and_again_after_many_other_files() {
    // More files than the facts keep the tables of.
    let files: Vec<(String, String)> = (0..300)
        .map(|file| (format!("A{file}.cs"), format!("class A{file} {{ int Size() {{ var text = \"a\"; return text.Length; }} }}\n")))
        .collect();
    let borrowed: Vec<(&str, &str)> = files.iter().map(|(path, text)| (path.as_str(), text.as_str())).collect();
    let project = project(&borrowed);
    let units: Vec<SourceUnit> = project.units.values().cloned().collect();
    let frontend = Arc::new(Counting::default());
    let facts = CSharpTypeFacts::of(&units, Arc::clone(&frontend) as Arc<dyn ward_analysis_api::domain::port::LanguageFrontend>);
    let asked = |path: &str| {
        let span = find(&project.trees[path], "primary_expression", "text.Length").expect("the expression").span;
        ward_analysis_api::domain::port::TypeFacts::facts_of(&facts, &project.units[path], &[span], &BTreeSet::from([FactKind::Type]))
    };
    let parses = || frontend.parses.load(std::sync::atomic::Ordering::SeqCst);
    let read = parses();
    let first = asked("A0.cs");
    assert!(*first != ward_analysis_api::domain::types::UnitTypeFacts::default(), "the type of the expression is known");
    assert_eq!(asked("A0.cs"), first);
    assert_eq!(parses(), read + 1, "asked twice in a row, parsed once");
    project.units.keys().filter(|path| *path != "A0.cs").for_each(|path| {
        asked(path);
    });
    let before = parses();
    assert_eq!(asked("A0.cs"), first, "the answer is the same");
    assert_eq!(parses(), before + 1, "a table that was dropped is built again");
}

#[test]
fn facts_over_a_given_tree_parse_nothing_and_answer_as_facts_that_parse() {
    use ward_analysis_api::domain::port::{LanguageFrontend, TypeFacts, WorkLimit};
    let text = "namespace N { class A { } class B { A a; } }";
    let unit = SourceUnit::new("a.cs", AnalysisLanguage::CSharp, text).expect("unit");
    let span = ward_analysis_api::domain::ir::Span::from_byte_range(text, 36..37).expect("span");
    let kinds = BTreeSet::from([FactKind::Type]);
    let ask = |given: bool| {
        let frontend = Arc::new(Counting::default());
        let facts = CSharpTypeFacts::of_with(std::slice::from_ref(&unit), Arc::clone(&frontend) as Arc<dyn LanguageFrontend>, Vec::new(), &WorkLimit::serial());
        let before = frontend.parses.load(std::sync::atomic::Ordering::SeqCst);
        let tree = CSharpFrontend.parse(&unit).tree;
        let found = if given { facts.facts_in(&unit, Some(&tree), &[span], &kinds) } else { facts.facts_of(&unit, &[span], &kinds) };
        (found.at(&span).clone(), frontend.parses.load(std::sync::atomic::Ordering::SeqCst) - before)
    };
    let (given, parsed) = ask(true);
    assert_eq!(parsed, 0);
    assert_eq!(given.ty.as_ref().map(|ty| ty.name.as_str()), Some("N.A"));
    assert_eq!(ask(false), (given, 1));
}
