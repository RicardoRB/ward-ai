//! The Kotlin API surface of `api-surface/kotlin` equals `surface.txt`, which the Kotlin reader of
//! 0.12.4 wrote for the same files and the same library classes (`library.txt`).

use std::collections::HashSet;
use std::fmt::Write as _;
use std::fs;
use std::path::Path;
use ward_analysis_api::domain::api::{
    ApiModifier,
    ApiLocation, ApiSurfaceReader, ApiType, ApiTypeParameter, ApiTypeRef,
};
use ward_analysis_api::domain::ir::{AnalysisLanguage, SourceUnit};
use ward_frontend::infrastructure::kotlin::KotlinFrontend;
use ward_lang_jvm::domain::api::KotlinApiSurfaceReader;

fn type_ref(found: &ApiTypeRef) -> String {
    format!("{}|{}|{}|{}", found.text, found.key, found.erasure, found.nullable)
}

fn type_parameters(found: &[ApiTypeParameter]) -> String {
    found
        .iter()
        .map(|parameter| {
            let bounds: Vec<String> = parameter.bounds.iter().map(type_ref).collect();
            format!("{}:{}:[{}]", parameter.name, parameter.variance, bounds.join(", "))
        })
        .collect::<Vec<_>>()
        .join("; ")
}

fn location(at: &ApiLocation) -> String {
    format!("{}:{}:{}", at.path, at.line, at.column)
}

fn lower<T: std::fmt::Debug>(value: &T) -> String {
    format!("{value:?}").to_lowercase()
}

fn dump(types: &[ApiType]) -> String {
    let mut out = String::new();
    for found in types {
        let supertypes: Vec<String> = found.supertypes.iter().map(type_ref).collect();
        let _ = writeln!(
            out,
            "type {} {} {} final={} sealed={} abstract={} <{}> super=[{}] @{}",
            found.name,
            lower(&found.kind),
            lower(&found.visibility),
            found.is_final,
            found.is_sealed,
            found.is_abstract,
            type_parameters(&found.type_parameters),
            supertypes.join(", "),
            location(&found.location)
        );
        for member in &found.members {
            let parameters: Vec<String> = member
                .parameters
                .iter()
                .map(|p| format!("{}{}", type_ref(&p.type_ref), if p.has_default { "=" } else { "" }))
                .collect();
            let _ = writeln!(
                out,
                "  {} {} {} static={} final={} abstract={} default={} varargs={} <{}> ({}) -> {} @{}",
                lower(&member.kind),
                member.name,
                lower(&member.visibility),
                member.modifiers.has(ApiModifier::Static),
                member.modifiers.has(ApiModifier::Final),
                member.modifiers.has(ApiModifier::Abstract),
                member.modifiers.has(ApiModifier::Default),
                member.modifiers.has(ApiModifier::Varargs),
                type_parameters(&member.type_parameters),
                parameters.join(", "),
                type_ref(&member.type_ref),
                location(&member.location)
            );
        }
    }
    out
}

#[test]
fn the_kotlin_surface_equals_the_one_of_0_12_4() {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../testdata/lang-jvm/api-surface/kotlin");
    let mut names: Vec<String> = fs::read_dir(&folder)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .filter(|name| name.ends_with(".kt"))
        .collect();
    names.sort();
    let units: Vec<SourceUnit> = names
        .iter()
        .map(|name| {
            let text = fs::read_to_string(folder.join(name)).unwrap();
            SourceUnit::new(name.clone(), AnalysisLanguage::Kotlin, text).unwrap()
        })
        .collect();
    let library_text = fs::read_to_string(folder.join("library.txt")).unwrap();
    let library: HashSet<&str> = library_text.lines().collect();
    let types = KotlinApiSurfaceReader
        .read(&units, &KotlinFrontend, &|name| library.contains(name))
        .unwrap();
    let expected = fs::read_to_string(folder.join("surface.txt")).unwrap();
    assert_eq!(dump(&types), expected);
}

#[test]
fn a_definitely_non_nullable_type_is_not_the_type_parameter_it_narrows() {
    let source = "package p\n\nfun <T> plain(a: T, b: List<T>): T = a\n\nfun <T> solid(a: T & Any, b: List<T & Any>): T & Any = a\n";
    let unit = SourceUnit::new("m.kt", AnalysisLanguage::Kotlin, source).unwrap();
    let types = KotlinApiSurfaceReader.read(&[unit], &KotlinFrontend, &|_| false).unwrap();
    let members: Vec<_> = types.iter().flat_map(|found| &found.members).collect();
    let written = |name: &str| {
        let member = members.iter().find(|member| member.name == name).unwrap();
        let mut texts: Vec<String> = member.parameters.iter().map(|p| p.type_ref.text.clone()).collect();
        texts.push(member.type_ref.text.clone());
        (texts, member.type_ref.nullable)
    };
    let (plain, _) = written("plain");
    let (solid, nullable) = written("solid");
    assert!(plain.iter().zip(&solid).all(|(a, b)| a != b), "{plain:?} {solid:?}");
    assert!(solid[0].ends_with("&Any") && solid[1].contains("&Any>"), "{solid:?}");
    assert!(!nullable);
}
