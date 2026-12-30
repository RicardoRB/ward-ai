//! [`ConditionalCode`] by the preprocessor and the parser of the C# frontend.

use crate::domain::newer::{ConditionalCode, Directive, DirectiveKind};
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_frontend::infrastructure::csharp::{CSharpFrontend, DirectiveKind as Read, directives, evaluate};

/// The conditional compilation as the C# frontend reads it.
#[derive(Debug, Clone, Copy, Default)]
pub struct FrontendConditionalCode;

impl ConditionalCode for FrontendConditionalCode {
    fn directives(&self, text: &str) -> Vec<Directive> {
        directives(text).into_iter().map(|found| Directive { start: found.start, kind: kind(found.kind) }).collect()
    }

    fn evaluate(&self, condition: &str, symbol: &dyn Fn(&str) -> Option<bool>) -> Option<bool> {
        evaluate(condition, symbol)
    }

    fn tree(&self, text: &str, symbols: &[String]) -> Option<SyntaxNode> {
        CSharpFrontend::shape_with_symbols(text, symbols).ok()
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
