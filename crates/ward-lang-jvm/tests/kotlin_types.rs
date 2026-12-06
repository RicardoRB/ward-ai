//! The native Kotlin type facts of every syntax node of each file under `types/kotlin`, compared
//! with the facts 0.12.4's `NativeJvmTypeFacts` gives the same file over the same JDK (the
//! `.facts` beside it). The files hold the scenarios of 0.12.x's Kotlin typer tests and, under
//! `rules/`, the fixtures of every Kotlin rule that ships a `types.json`; each folder under
//! `projects/` is a project whose `App.kt` uses the classes of the Java files beside it, found by
//! package as 0.12.x found them in the source roots. A member list longer than 20 is its count.
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use ward_analysis_api::domain::ir::{AnalysisLanguage, SourceUnit, Span, SyntaxNode};
use ward_analysis_api::domain::port::{LanguageFrontend, TypeFacts};
use ward_analysis_api::domain::types::{CallTarget, ConstantValue, FactKind, SpanFacts, TypeMembers, TypeRef, TypeShape, UnitTypeFacts};
use ward_frontend::infrastructure::java::JavaFrontend;
use ward_frontend::infrastructure::kotlin::KotlinFrontend;
use ward_lang_jvm::domain::types::KotlinTypeFacts;
use ward_lang_jvm::infrastructure::types::JdkImage;

const UNIT: &str = "src/App.kt";
/// A longer member list is written as its count.
const LISTED: usize = 20;

fn folder() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../ward-lang-jvm/src/test/resources/types/kotlin")
}

fn collect(node: &SyntaxNode, spans: &mut Vec<Span>) {
    let known = spans.iter().any(|span| span.start_offset() == node.span.start_offset() && span.end_offset() == node.span.end_offset());
    if !known {
        spans.push(node.span);
    }
    node.children.iter().for_each(|part| collect(part, spans));
}

fn reference(ty: Option<&TypeRef>) -> String {
    let Some(ty) = ty else { return "?".to_owned() };
    let arguments = if ty.arguments.is_empty() { String::new() } else { format!("<{}>", ty.arguments.iter().map(|a| reference(Some(a))).collect::<Vec<_>>().join(",")) };
    format!("{}{arguments}{}", ty.name, "[]".repeat(ty.array_depth))
}

fn references(list: &[TypeRef]) -> String {
    format!("[{}]", list.iter().map(|ty| reference(Some(ty))).collect::<Vec<_>>().join(","))
}

fn listed(list: &[String]) -> String {
    format!("[{}]", list.join(", "))
}

fn call(target: &CallTarget) -> String {
    let parameters: Vec<String> = target.parameters.iter().map(|p| reference(Some(p))).collect();
    let annotations = if target.annotations.is_empty() { String::new() } else { format!(" {}", listed(&target.annotations)) };
    format!(
        "{}#{}({}):{}{}{annotations}",
        reference(target.declaring_type.as_ref()),
        target.name,
        parameters.join(","),
        reference(target.return_type.as_ref()),
        if target.is_static { " static" } else { "" }
    )
}

fn shape(shape: &TypeShape) -> String {
    format!(
        "{}{}{} {}",
        format!("{:?}", shape.kind).to_lowercase(),
        if shape.is_final { " final" } else { "" },
        if shape.is_abstract { " abstract" } else { "" },
        references(&shape.supertypes)
    )
}

/// The names of a member list in order, or their count past 20.
fn names(list: &[String]) -> String {
    if list.len() <= LISTED { listed(list) } else { list.len().to_string() }
}

fn members(members: &TypeMembers) -> String {
    let components: Vec<String> = members.components.iter().map(|c| reference(c.ty.as_ref())).collect();
    format!(
        "anc={} m={} f={} im={} if={} comp={}",
        references(&members.ancestors),
        names(&members.methods.iter().map(|m| m.name.clone()).collect::<Vec<_>>()),
        names(&members.fields.iter().map(|f| f.name.clone()).collect::<Vec<_>>()),
        members.inherited_methods.len(),
        members.inherited_fields.len(),
        listed(&components)
    )
}

fn constant(value: &ConstantValue) -> String {
    match value {
        ConstantValue::Text(text) => text.clone(),
        ConstantValue::Bool(flag) => flag.to_string(),
        ConstantValue::Long(number) => number.to_string(),
        ConstantValue::Double(number) => number.to_string(),
    }
}

fn render(facts: &SpanFacts) -> String {
    let mut out = String::new();
    if let Some(ty) = &facts.ty {
        out += &format!(" | type={}", reference(Some(ty)));
    }
    if let Some(target) = &facts.call {
        out += &format!(" | call={}", call(target));
    }
    if !facts.annotations.is_empty() {
        out += &format!(" | ann={}", listed(&facts.annotations));
    }
    if !facts.scopes.is_empty() {
        out += &format!(" | scopes={}", listed(&facts.scopes));
    }
    if !facts.overrides.is_empty() {
        out += &format!(" | over={}", listed(&facts.overrides.iter().map(call).collect::<Vec<_>>()));
    }
    if !facts.thrown.is_empty() {
        out += &format!(" | thrown={}", references(&facts.thrown));
    }
    if let Some(value) = &facts.constant {
        out += &format!(" | const={}", constant(value));
    }
    if let Some(found) = &facts.shape {
        out += &format!(" | shape={}", shape(found));
    }
    if let Some(found) = &facts.members {
        out += &format!(" | members={}", members(found));
    }
    out
}

/// The Java files under `folder`, parsed, by path.
fn java_trees(folder: &Path, trees: &mut BTreeMap<String, SyntaxNode>) {
    for entry in fs::read_dir(folder).expect("folder").filter_map(Result::ok) {
        let path = entry.path();
        if path.is_dir() {
            java_trees(&path, trees);
        } else if path.extension().is_some_and(|ext| ext == "java") {
            let name = path.to_string_lossy().into_owned();
            let unit = SourceUnit::new(&name, AnalysisLanguage::Java, fs::read_to_string(&path).expect("java")).expect("unit");
            trees.insert(name, JavaFrontend.parse(&unit).tree);
        }
    }
}

/// The facts of the Kotlin file `file`, which sees the classes of the Java files `java`.
fn dump(file: &Path, java: &BTreeMap<String, SyntaxNode>) -> String {
    let text = fs::read_to_string(file).expect("source");
    let unit = SourceUnit::new(UNIT, AnalysisLanguage::Kotlin, &text).expect("unit");
    let tree = KotlinFrontend.parse(&unit).tree;
    let mut spans = Vec::new();
    collect(&tree, &mut spans);
    let library = Arc::new(JdkImage::from_environment().expect("a JDK to read classes from"));
    let facts = KotlinTypeFacts::new(library, Arc::new(JavaFrontend)).of(BTreeMap::from([(UNIT.to_owned(), tree)]), java);
    let kinds = BTreeSet::from([
        FactKind::Type,
        FactKind::Shape,
        FactKind::Call,
        FactKind::Annotations,
        FactKind::Overrides,
        FactKind::Throws,
        FactKind::Constant,
        FactKind::Members,
    ]);
    let answered = facts.facts_of(&unit, &spans, &kinds);
    let lines: BTreeMap<(usize, usize), String> = spans
        .iter()
        .filter_map(|span| {
            let rendered = render(answered.at(span));
            (!rendered.is_empty()).then(|| ((span.start_offset(), span.end_offset()), format!("{}{rendered}", UnitTypeFacts::key(span))))
        })
        .collect();
    lines.into_values().map(|line| line + "\n").collect()
}

#[test]
fn every_file_gives_the_facts_of_0_12_4() {
    let mut cases: Vec<(PathBuf, PathBuf, BTreeMap<String, SyntaxNode>)> = [folder(), folder().join("rules")]
        .iter()
        .flat_map(|dir| fs::read_dir(dir).expect("folder").filter_map(|entry| Some(entry.ok()?.path())))
        .filter(|path| path.extension().is_some_and(|ext| ext == "kt"))
        .map(|file| (file.clone(), file.with_extension("facts"), BTreeMap::new()))
        .collect();
    for project in fs::read_dir(folder().join("projects")).expect("projects").filter_map(Result::ok) {
        let mut java = BTreeMap::new();
        java_trees(&project.path(), &mut java);
        cases.push((project.path().join("App.kt"), project.path().join("App.facts"), java));
    }
    cases.sort_by(|a, b| a.0.cmp(&b.0));
    let differing: Vec<String> = cases
        .iter()
        .filter_map(|(file, golden, java)| {
            let expected = fs::read_to_string(golden).expect("golden");
            let found = dump(file, java);
            let expected = if expected.trim().is_empty() { String::new() } else { expected };
            (found != expected).then(|| format!("{}\n--- expected\n{expected}--- found\n{found}", file.display()))
        })
        .collect();
    assert!(differing.is_empty(), "{} of {} files differ:\n{}", differing.len(), cases.len(), differing.join("\n"));
}
