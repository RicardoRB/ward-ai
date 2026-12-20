//! The C# reader of the API surface: the unit cases of 0.12.x's `CSharpApiSurfaceReaderTest` and
//! `CSharpApiSurfaceReaderSignaturesTest`, and every `api-compat/csharp/<fixture>` pair
//! (`baseline`, `revision`), which gives the changes of its `expected.txt`.

use std::fs;
use std::path::{Path, PathBuf};
use ward_analysis_api::domain::api::{ApiMemberKind, ApiSurfaceReader, ApiType, ApiVisibility};
use ward_analysis_api::domain::ir::{AnalysisLanguage, SourceUnit};
use ward_frontend::infrastructure::csharp::CSharpFrontend;
use ward_lang_csharp::domain::api::CSharpApiSurfaceReader;
use ward_native_gates::domain::api_compat::compare;

fn read_units(units: &[SourceUnit]) -> Vec<ApiType> {
    CSharpApiSurfaceReader.read(units, &CSharpFrontend, &|_| false).expect("readable")
}

fn read(source: &str) -> Vec<ApiType> {
    read_units(&[SourceUnit::new("a.cs", AnalysisLanguage::CSharp, source).expect("unit")])
}

fn type_of(source: &str, name: &str) -> ApiType {
    read(source).into_iter().find(|t| t.name == name).expect("type")
}

fn member_names(api: &ApiType) -> Vec<&str> {
    api.members.iter().map(|m| m.name.as_str()).collect()
}

#[test]
fn public_methods_are_api_and_private_ones_are_not() {
    let client = type_of("namespace N { public class C { public int F(string s) => 1; void G() {} } }", "N.C");
    assert_eq!(client.visibility, ApiVisibility::Public);
    let f = client.members.iter().find(|m| m.name == "F").expect("F");
    assert_eq!(f.visibility, ApiVisibility::Public);
    assert!(client.members.iter().filter(|m| m.name == "G").all(|m| !client.exposes(m)));
}

#[test]
fn a_top_level_type_without_modifier_is_internal() {
    assert_eq!(type_of("class C {}", "C").visibility, ApiVisibility::Package);
}

#[test]
fn nested_and_generic_types_are_named_like_metadata() {
    let names: Vec<String> = read("namespace N; public class Outer { public class Inner {} } public class G<T> {}")
        .into_iter()
        .map(|t| t.name)
        .collect();
    assert_eq!(names, ["N.G`1", "N.Outer", "N.Outer.Inner"]);
}

#[test]
fn properties_are_accessor_methods() {
    let c = type_of("public class C { public int A { get; set; } public int B { get; } }", "C");
    let names = member_names(&c);
    assert!(["get_A", "set_A", "get_B"].iter().all(|n| names.contains(n)));
    assert!(!names.contains(&"set_B"));
}

#[test]
fn a_class_without_constructor_has_the_default_one() {
    let c = type_of("public class C {}", "C");
    assert_eq!(c.members.iter().map(|m| m.kind).collect::<Vec<_>>(), [ApiMemberKind::Constructor]);
    assert!(c.extendable());
}

#[test]
fn protected_members_of_a_sealed_class_are_not_api() {
    let c = type_of("public sealed class C { protected void P() {} }", "C");
    assert!(c.members.iter().filter(|m| m.name == "P").all(|m| !c.exposes(m)));
}

#[test]
fn type_variables_are_compared_by_position() {
    let key = |source: &str| {
        let c = type_of(source, "C");
        let f = c.members.iter().find(|m| m.name == "F").expect("F");
        f.parameters[0].type_ref.key.clone()
    };
    assert_eq!(key("public class C { public T F<T>(T x) => x; }"), key("public class C { public U F<U>(U x) => x; }"));
}

#[test]
fn interface_members_are_public_and_abstract() {
    let i = type_of("public interface I { void M(); }", "I");
    let signatures: Vec<String> = i.members.iter().map(|m| m.signature()).collect();
    assert_eq!(signatures, ["public abstract void M()"]);
}

#[test]
fn a_syntax_error_is_reported() {
    let unit = SourceUnit::new("a.cs", AnalysisLanguage::CSharp, "public class C { void ( }").expect("unit");
    let failed = CSharpApiSurfaceReader.read(&[unit], &CSharpFrontend, &|_| false).expect_err("syntax error");
    assert_eq!(failed.path, "a.cs");
    assert!(failed.message.starts_with("syntax error at line 1"), "{}", failed.message);
}

#[test]
fn a_syntax_error_is_reported_at_the_token_the_parser_could_not_accept() {
    let text = "public class C {\n    int a;\n    42;\n}\n";
    let unit = SourceUnit::new("a.cs", AnalysisLanguage::CSharp, text).expect("unit");
    let failed = CSharpApiSurfaceReader.read(&[unit], &CSharpFrontend, &|_| false).expect_err("syntax error");
    assert!(failed.message.starts_with("syntax error at line 3"), "{}", failed.message);
}

#[test]
fn the_reader_reads_csharp() {
    assert_eq!(CSharpApiSurfaceReader.language(), AnalysisLanguage::CSharp);
}

fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testdata/api-compat/csharp")
}

fn side(dir: &Path) -> Vec<ApiType> {
    let mut paths: Vec<PathBuf> = fs::read_dir(dir).expect("side").flatten().map(|e| e.path()).collect();
    paths.sort();
    let units: Vec<SourceUnit> = paths
        .iter()
        .filter(|p| p.extension().is_some_and(|e| e == "cs"))
        .map(|path| {
            let name = path.file_name().expect("name").to_string_lossy().into_owned();
            SourceUnit::new(name, AnalysisLanguage::CSharp, fs::read_to_string(path).expect("source")).expect("unit")
        })
        .collect();
    read_units(&units)
}

#[test]
fn every_fixture_matches_its_expected_changes() {
    let mut dirs: Vec<PathBuf> = fs::read_dir(fixtures()).expect("fixtures").flatten().map(|e| e.path()).filter(|p| p.is_dir()).collect();
    dirs.sort();
    assert_eq!(dirs.len(), 21);
    for dir in dirs {
        let changes = compare(&side(&dir.join("baseline")), &side(&dir.join("revision")), &|_| true);
        let actual: Vec<String> = changes
            .iter()
            .map(|c| format!("{}:{}:{} api-compat:{} {}", c.location.path, c.location.line, c.location.column, c.kind, c.message()))
            .collect();
        let expected = fs::read_to_string(dir.join("expected.txt")).expect("expected.txt");
        assert_eq!(actual, expected.lines().collect::<Vec<_>>(), "fixture {}", dir.display());
    }
}

/// One line per type and one per member: what the reader keeps of each declaration shape.
fn dump(types: &[ApiType]) -> String {
    let mut out = String::new();
    for api in types {
        let supers: Vec<&str> = api.supertypes.iter().map(|s| s.key.as_str()).collect();
        let parameters: Vec<String> =
            api.type_parameters.iter().map(|p| format!("{}:{}", p.name, p.bounds.iter().map(|b| b.key.as_str()).collect::<Vec<_>>().join("&"))).collect();
        out.push_str(&format!(
            "{} {:?} {:?} final={} abstract={} supers=[{}] tparams=[{}]\n",
            api.name,
            api.kind,
            api.visibility,
            api.is_final,
            api.is_abstract,
            supers.join(","),
            parameters.join(",")
        ));
        for m in &api.members {
            let keys: Vec<String> = m.parameters.iter().map(|p| format!("{}{}", p.type_ref.key, if p.has_default { "=" } else { "" })).collect();
            out.push_str(&format!("  {}:{} {} | {} | {}\n", m.location.line, m.location.column, m.signature(), m.id(), keys.join(",")));
        }
    }
    out
}

#[test]
fn every_declaration_shape_gives_the_committed_api() {
    let golden = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/golden");
    let source = fs::read_to_string(golden.join("api-shapes.cs")).expect("source");
    let actual = dump(&read(&source));
    if std::env::var_os("WARD_GOLDEN_WRITE").is_some() {
        fs::write(golden.join("api-shapes.txt"), &actual).expect("golden");
    }
    assert_eq!(actual, fs::read_to_string(golden.join("api-shapes.txt")).expect("api-shapes.txt"));
}
