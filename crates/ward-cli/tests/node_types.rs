//! The native TypeScript facts that the `ward` gate opens over a project answer what `tsc` answered
//! for the committed fixture, as 0.12.x's `NativeNodeTypesTest` checks them; without the packages or
//! the TypeScript library the types stay unknown.
#![forbid(unsafe_code)]

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};
use ward_analysis_api::domain::ir::{AnalysisLanguage, SourceUnit, Span};
use ward_analysis_api::domain::types::{FactKind, UnitTypeFacts};
use ward_analysis_engine::application::rule::parse_type_facts;
use ward_cli::application::analysis::TypeFactsAdapters;
use ward_cli::infrastructure::analysis::NodeTypeFactsAdapters;

const PATH: &str = "src/app.ts";
const USE: &str = "src/use.ts";

fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testdata/fixtures/native-types/typescript")
}

fn project(name: &str) -> PathBuf {
    let root = std::env::temp_dir().join(format!("ward-node-types-{name}-{}", std::process::id()));
    ward_analysis_api::domain::best_effort::best_effort("temp-dir-removal-failed", fs::remove_dir_all(&root));
    root
}

fn write(root: &Path, path: &str, text: &str) {
    let file = root.join(path);
    fs::create_dir_all(file.parent().unwrap()).unwrap();
    fs::write(file, text).unwrap();
}

fn span(text: &str, token: &str) -> Span {
    let at = text.rfind(token).unwrap();
    Span::from_byte_range(text, at..at + token.len()).unwrap()
}

fn ask(root: &Path, path: &str, text: &str, spans: &[Span]) -> std::sync::Arc<UnitTypeFacts> {
    let kinds: BTreeSet<FactKind> = [FactKind::Type, FactKind::Shape, FactKind::Call, FactKind::Annotations, FactKind::Overrides, FactKind::Throws, FactKind::Constant, FactKind::Members].into();
    let unit = SourceUnit::new(path, AnalysisLanguage::TypeScript, text).unwrap();
    NodeTypeFactsAdapters::default().for_project(root)[0].1.facts_of(&unit, spans, &kinds)
}

#[test]
fn answers_the_same_facts_as_the_fixture_json() {
    let root = project("fixture");
    let text = fs::read_to_string(fixtures().join("src/app.ts")).unwrap();
    write(&root, PATH, &text);
    write(&root, "node_modules/typescript/lib/lib.es5.d.ts", "interface Math { max(...values: number[]): number; }\ndeclare var Math: Math;\n");
    write(&root, "node_modules/typescript/lib/lib.d.ts", "/*! ****\nCopyright (c) the authors\n**** */\n\n/// <reference lib=\"es5\" />\n");
    let expected = parse_type_facts(&fs::read_to_string(fixtures().join("types.json")).unwrap()).unwrap();
    let max = span(&text, "Math.max(1, 2)");
    let base = span(&text, &text[text.find("abstract class Base").unwrap()..text.find("class Impl").unwrap() - 1]);
    let implementation = span(&text, &text[text.find("class Impl").unwrap()..text.find("const biggest").unwrap() - 1]);
    let run = span(&text, "run(): number {\n    return 1;\n  }");
    let nope = span(&text, "nope.value");

    let actual = ask(&root, PATH, &text, &[max, base, implementation, run, nope]);

    assert!(actual.call_target(&max).is_some());
    assert_eq!(actual.call_target(&max), expected.call_target(&max));
    assert!(actual.type_of(&max).is_some());
    assert_eq!(actual.type_of(&max), expected.type_of(&max));
    assert!(actual.shape_of(&base).is_some());
    assert_eq!(actual.shape_of(&base), expected.shape_of(&base));
    assert_eq!(actual.shape_of(&implementation), expected.shape_of(&implementation));
    assert_eq!(actual.at(&run).more.overrides.len(), 1);
    assert_eq!(actual.at(&run).more.overrides, expected.at(&run).more.overrides);
    assert!(actual.type_of(&nope).is_none());
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn leaves_types_unknown_without_the_packages_or_the_type_script_library() {
    let root = project("bare");
    let text = "import { load } from \"missing\";\nconst a = load(1);\nconst b = Math.max(1, 2);\n";
    write(&root, USE, text);
    let (load, max) = (span(text, "load(1)"), span(text, "Math.max(1, 2)"));

    let facts = ask(&root, USE, text, &[load, max]);

    assert!(facts.type_of(&load).is_none() && facts.type_of(&max).is_none());
    fs::remove_dir_all(root).unwrap();
}
