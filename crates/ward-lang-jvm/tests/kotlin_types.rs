//! The native Kotlin type facts of every syntax node of each file under `types/kotlin`, compared
//! with the facts 0.12.4's `NativeJvmTypeFacts` gives the same file over the same JDK (the
//! `.facts` beside it). The files hold the scenarios of 0.12.x's Kotlin typer tests and, under
//! `rules/`, the fixtures of every Kotlin rule that ships a `types.json`. A member list names each
//! member once without the synthetic ones, and ancestors are sorted, where the shared class-file
//! reader differs from 0.12.4's for every JVM language.
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use ward_analysis_api::domain::ir::{AnalysisLanguage, SourceUnit, Span, SyntaxNode};
use ward_analysis_api::domain::port::{LanguageFrontend, TypeFacts};
use ward_analysis_api::domain::types::{CallTarget, ConstantValue, FactKind, SpanFacts, TypeMembers, TypeRef, TypeShape, UnitTypeFacts};
use ward_frontend::infrastructure::kotlin::KotlinFrontend;
use ward_lang_jvm::domain::types::KotlinTypeFacts;
use ward_lang_jvm::infrastructure::types::JdkImage;

const UNIT: &str = "src/App.kt";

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

/// The distinct names of a member list, without the synthetic members, which the class-file reader
/// of 0.13.0 leaves out and 0.12.4's kept.
fn names(list: Vec<String>) -> String {
    let kept: BTreeSet<String> = list.into_iter().filter(|name| !name.starts_with('$') && !name.starts_with("lambda$") && !name.starts_with("access$") && name != "<clinit>").collect();
    let kept: Vec<String> = kept.into_iter().collect();
    if kept.len() <= 20 { listed(&kept) } else { kept.len().to_string() }
}

fn members(members: &TypeMembers) -> String {
    // Sorted: for an interface, 0.12.4 lists `Object` first and 0.13.0 last.
    let mut ancestors = members.ancestors.clone();
    ancestors.sort_by(|a, b| a.name.cmp(&b.name));
    let components: Vec<String> = members.components.iter().map(|c| reference(c.ty.as_ref())).collect();
    format!(
        "anc={} m={} f={} im={} if={} comp={}",
        references(&ancestors),
        names(members.methods.iter().map(|m| m.name.clone()).collect()),
        names(members.fields.iter().map(|f| f.name.clone()).collect()),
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

fn dump(file: &Path) -> String {
    let text = fs::read_to_string(file).expect("source");
    let unit = SourceUnit::new(UNIT, AnalysisLanguage::Kotlin, &text).expect("unit");
    let tree = KotlinFrontend.parse(&unit).tree;
    let mut spans = Vec::new();
    collect(&tree, &mut spans);
    let library = Arc::new(JdkImage::from_environment().expect("a JDK to read classes from"));
    let facts = KotlinTypeFacts::of(library, BTreeMap::from([(UNIT.to_owned(), tree)]));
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
    let mut files: Vec<PathBuf> = [folder(), folder().join("rules")]
        .iter()
        .flat_map(|dir| fs::read_dir(dir).expect("folder").filter_map(|entry| Some(entry.ok()?.path())))
        .filter(|path| path.extension().is_some_and(|ext| ext == "kt"))
        .collect();
    files.sort();
    let differing: Vec<String> = files
        .iter()
        .filter_map(|file| {
            let expected = fs::read_to_string(file.with_extension("facts")).expect("golden");
            let found = dump(file);
            let expected = if expected.trim().is_empty() { String::new() } else { expected };
            (found != expected).then(|| format!("{}\n--- expected\n{expected}--- found\n{found}", file.display()))
        })
        .collect();
    assert!(differing.is_empty(), "{} of {} files differ:\n{}", differing.len(), files.len(), differing.join("\n"));
}
