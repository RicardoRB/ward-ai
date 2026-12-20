//! Small readers of the TypeScript and JavaScript syntax tree that the smell checks share.

use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::{COMMENT_KIND, leaf_text, leaves};

/// The direct children of `node` of one kind.
pub(super) fn children_of<'a>(node: &'a SyntaxNode, kind: &'a str) -> impl Iterator<Item = &'a SyntaxNode> {
    node.children.iter().filter(move |child| child.kind == kind)
}

/// The first direct child of `node` of one kind.
pub(super) fn child<'a>(node: &'a SyntaxNode, kind: &str) -> Option<&'a SyntaxNode> {
    node.children.iter().find(|child| child.kind == kind)
}

/// The texts of the token leaves below `node`, in source order, comments left out.
pub(super) fn words(node: &SyntaxNode) -> Vec<&str> {
    leaves(node).into_iter().map(leaf_text).collect()
}

/// Whether the tree below `node` holds a comment.
pub(super) fn holds_comment(node: &SyntaxNode) -> bool {
    node.kind == COMMENT_KIND || node.children.iter().any(holds_comment)
}

/// The statements of a `functionBody`, in order.
pub(super) fn statements(body: &SyntaxNode) -> Vec<&SyntaxNode> {
    children_of(body, "sourceElements")
        .flat_map(|list| children_of(list, "sourceElement"))
        .flat_map(|element| children_of(element, "statement"))
        .filter_map(|statement| statement.children.first())
        .collect()
}

#[cfg(test)]
pub(super) mod fixtures {
    use ward_analysis_api::domain::ir::{AnalysisLanguage, SourceUnit, SyntaxNode};
    use ward_analysis_api::domain::port::LanguageFrontend;
    use ward_frontend::{JavaScriptFrontend, TypeScriptFrontend};

    /// The unit and the tree of one file of source text.
    pub(in crate::domain::checks::smells) fn parsed(path: &str, text: &str) -> (SourceUnit, SyntaxNode) {
        let language = if path.ends_with(".js") { AnalysisLanguage::JavaScript } else { AnalysisLanguage::TypeScript };
        let unit = SourceUnit::new(path, language, text).expect("a valid unit");
        let tree = if path.ends_with(".js") {
            JavaScriptFrontend.parse(&unit).tree
        } else {
            TypeScriptFrontend.parse(&unit).tree
        };
        (unit, tree)
    }
}
