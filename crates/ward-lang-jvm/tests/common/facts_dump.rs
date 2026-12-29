//! Writes the type facts of every syntax node of a unit as 0.12.4's dump tool wrote them: one line
//! per span that has facts, in span order. A member list longer than 20 is its count.
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;
use ward_analysis_api::domain::ir::{AnalysisLanguage, SourceUnit, Span, SyntaxNode};
use ward_analysis_api::domain::port::{LanguageFrontend, TypeFacts};
use ward_analysis_api::domain::types::{CallTarget, ConstantValue, FactKind, SpanFacts, TypeMembers, TypeRef, TypeShape, UnitTypeFacts};

/// A longer member list is written as its count.
const LISTED: usize = 20;

/// The files of `language` under `folder` and its subfolders, parsed with `frontend`, by path.
pub fn sources(folder: &Path, language: AnalysisLanguage, frontend: &dyn LanguageFrontend, trees: &mut BTreeMap<String, SyntaxNode>) {
    let extension = if language == AnalysisLanguage::Kotlin { "kt" } else { "java" };
    for entry in fs::read_dir(folder).expect("folder").filter_map(Result::ok) {
        let path = entry.path();
        if path.is_dir() {
            sources(&path, language, frontend, trees);
        } else if path.extension().is_some_and(|ext| ext == extension) {
            let name = path.to_string_lossy().replace(std::path::MAIN_SEPARATOR, "/");
            let unit = SourceUnit::new(&name, language, fs::read_to_string(&path).expect("source")).expect("unit");
            trees.insert(name, frontend.parse(&unit).tree);
        }
    }
}

/// The facts `facts` give every node of the unit `unit`, whose tree is `tree`.
pub fn dump(facts: &dyn TypeFacts, unit: &SourceUnit, tree: &SyntaxNode) -> String {
    let mut spans = Vec::new();
    collect(tree, &mut spans);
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
    let answered = facts.facts_of(unit, &spans, &kinds);
    let lines: BTreeMap<(usize, usize), String> = spans
        .iter()
        .filter_map(|span| {
            let rendered = render(answered.at(span));
            (!rendered.is_empty()).then(|| ((span.start_offset(), span.end_offset()), format!("{}{rendered}", UnitTypeFacts::key(span))))
        })
        .collect();
    lines.into_values().map(|line| line + "\n").collect()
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
    if !facts.more.scopes.is_empty() {
        out += &format!(" | scopes={}", listed(&facts.more.scopes));
    }
    if !facts.more.overrides.is_empty() {
        out += &format!(" | over={}", listed(&facts.more.overrides.iter().map(call).collect::<Vec<_>>()));
    }
    if !facts.more.thrown.is_empty() {
        out += &format!(" | thrown={}", references(&facts.more.thrown));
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
