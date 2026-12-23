//! Runs the native Java type facts over source text, reading JDK classes from the JDK that runs
//! the tests.
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;
use ward_analysis_api::domain::ir::{AnalysisLanguage, SourceUnit, Span, SyntaxNode};
use ward_analysis_api::domain::port::{LanguageFrontend, TypeFacts};
use ward_analysis_api::domain::types::{CallTarget, FactKind, Nullness, TypeRef, UnitTypeFacts};
use ward_frontend::infrastructure::java::JavaFrontend;
use ward_frontend::infrastructure::kotlin::KotlinFrontend;
use ward_lang_jvm::domain::types::{JavaTypeFacts, JvmLibrary};
use ward_lang_jvm::infrastructure::types::JdkImage;

const MAIN: &str = "src/App.java";

pub struct Probe {
    text: String,
    unit: SourceUnit,
    facts: JavaTypeFacts,
}

impl Probe {
    pub fn of(text: &str) -> Self {
        Self::new(text, &[])
    }

    /// The text as `src/App.java`, with the sources of the other classes by binary name.
    pub fn new(text: &str, others: &[(&str, &str)]) -> Self {
        let library = Arc::new(JdkImage::from_environment().expect("a JDK to read classes from"));
        Self::over(library, text, others)
    }

    /// As [`Probe::new`], reading library classes from `library`.
    pub fn over(library: Arc<dyn JvmLibrary>, text: &str, others: &[(&str, &str)]) -> Self {
        let mut trees: BTreeMap<String, SyntaxNode> = BTreeMap::new();
        let unit = SourceUnit::new(MAIN, AnalysisLanguage::Java, text).expect("unit");
        trees.insert(MAIN.to_owned(), JavaFrontend.parse(&unit).tree);
        for (name, source) in others {
            let path = format!("src/{}.java", name.replace('.', "/"));
            let other = SourceUnit::new(&path, AnalysisLanguage::Java, *source).expect("unit");
            trees.insert(path, JavaFrontend.parse(&other).tree);
        }
        Self { text: text.to_owned(), unit, facts: JavaTypeFacts::new(library, Arc::new(KotlinFrontend)).of(trees, &BTreeMap::new()) }
    }

    /// The span of the last occurrence of `token`.
    pub fn span(&self, token: &str) -> Span {
        let start = self.text.rfind(token).unwrap_or_else(|| panic!("no {token}"));
        Span::from_byte_range(&self.text, start..start + token.len()).expect("span")
    }

    pub fn at(&self, span: &Span) -> Arc<UnitTypeFacts> {
        self.facts.facts_of(&self.unit, &[*span], &BTreeSet::from_iter([
            FactKind::Type,
            FactKind::Shape,
            FactKind::Call,
            FactKind::Annotations,
            FactKind::Overrides,
            FactKind::Throws,
            FactKind::Constant,
            FactKind::Members,
        ]))
    }

    pub fn tree(&self) -> SyntaxNode {
        JavaFrontend.parse(&self.unit).tree
    }

    /// The facts of every expression of the unit.
    pub fn every_expression(&self) -> Arc<UnitTypeFacts> {
        fn spans(node: &SyntaxNode, found: &mut Vec<Span>) {
            if node.kind == "expression" {
                found.push(node.span);
            }
            node.children.iter().for_each(|child| spans(child, found));
        }
        let mut found = Vec::new();
        spans(&self.tree(), &mut found);
        self.facts.facts_of(&self.unit, &found, &BTreeSet::from_iter([FactKind::Type, FactKind::Shape, FactKind::Call, FactKind::Members]))
    }

    /// The type display of the last occurrence of `token`, `?` when unknown.
    pub fn type_of(&self, token: &str) -> String {
        let span = self.span(token);
        self.at(&span).type_of(&span).map_or_else(|| "?".to_owned(), show)
    }

    pub fn call(&self, token: &str) -> Option<CallTarget> {
        let span = self.span(token);
        self.at(&span).call_target(&span).cloned()
    }

    pub fn nullness(&self, token: &str) -> Nullness {
        let span = self.span(token);
        self.at(&span).nullness(&span)
    }
}

fn show(reference: &TypeRef) -> String {
    let arguments = if reference.arguments.is_empty() {
        String::new()
    } else {
        format!("<{}>", reference.arguments.iter().map(show).collect::<Vec<_>>().join(", "))
    };
    format!("{}{}{arguments}", reference.name, "[]".repeat(reference.array_depth))
}
