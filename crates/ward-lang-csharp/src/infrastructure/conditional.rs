//! [`ConditionalCode`] by the preprocessor and the parser of the C# frontend.

use crate::domain::newer::{ConditionalCode, Directive, DirectiveKind};
use std::collections::{BTreeSet, VecDeque};
use std::sync::{Arc, Mutex, PoisonError};
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_frontend::infrastructure::csharp::{CSharpFrontend, DirectiveKind as Read, directives, evaluate};

/// How many files keep their branch trees: the rules of a file run together, so a few for each
/// thread are enough for all of them to share one parse.
const KEPT: usize = 32;

/// The trees of the branches of one file, by what they were asked for.
struct Parsed {
    text: String,
    builds: Vec<Vec<String>>,
    trees: Arc<[SyntaxNode]>,
}

/// The conditional compilation as the C# frontend reads it, which parses the branches of a file
/// once for all the rules that ask.
#[derive(Default)]
pub struct FrontendConditionalCode {
    recent: Mutex<VecDeque<Parsed>>,
}

impl FrontendConditionalCode {
    fn kept(&self, text: &str, builds: &[Vec<String>]) -> Option<Arc<[SyntaxNode]>> {
        let recent = self.recent.lock().unwrap_or_else(PoisonError::into_inner);
        recent.iter().find(|parsed| parsed.text == text && parsed.builds == builds).map(|parsed| Arc::clone(&parsed.trees))
    }

    fn keep(&self, parsed: Parsed) {
        let mut recent = self.recent.lock().unwrap_or_else(PoisonError::into_inner);
        recent.truncate(KEPT - 1);
        recent.push_front(parsed);
    }
}

fn parse(text: &str, builds: &[Vec<String>]) -> Vec<SyntaxNode> {
    let mut seen = BTreeSet::from([CSharpFrontend::compiled_text(text, &[])]);
    let others = builds.iter().filter(|symbols| seen.insert(CSharpFrontend::compiled_text(text, symbols)));
    others.filter_map(|symbols| CSharpFrontend::shape_with_symbols(text, symbols).ok()).collect()
}

impl ConditionalCode for FrontendConditionalCode {
    fn directives(&self, text: &str) -> Vec<Directive> {
        directives(text).into_iter().map(|found| Directive { start: found.start, kind: kind(found.kind) }).collect()
    }

    fn evaluate(&self, condition: &str, symbol: &dyn Fn(&str) -> Option<bool>) -> Option<bool> {
        evaluate(condition, symbol)
    }

    fn branches(&self, text: &str, builds: &[Vec<String>]) -> Arc<[SyntaxNode]> {
        if let Some(trees) = self.kept(text, builds) {
            return trees;
        }
        let trees: Arc<[SyntaxNode]> = Arc::from(parse(text, builds));
        self.keep(Parsed { text: text.to_owned(), builds: builds.to_vec(), trees: Arc::clone(&trees) });
        trees
    }
}

fn kind(read: Read) -> DirectiveKind {
    match read {
        Read::If(condition) => DirectiveKind::If(condition),
        Read::Elif(condition) => DirectiveKind::Elif(condition),
        Read::Else => DirectiveKind::Else,
        Read::Endif => DirectiveKind::Endif,
        Read::Define(symbol) => DirectiveKind::Define(symbol),
        Read::Undefine(symbol) => DirectiveKind::Undefine(symbol),
    }
}
