//! The checks on comments and documentation.
use super::factories::{finder, value_finder};
use crate::domain::checks::comments;
use crate::domain::checks::docs;
use crate::domain::checks::documentation;
use crate::domain::checks::commented_out_code::{CommentedOutCode, ParseFragment};
use ward_analysis_engine::application::rule::{BuiltCheck, CheckFactory};

/// `swift-commented-out-code`; `parse` reads the code that a comment may hold.
fn commented_out_code(parse: ParseFragment) -> CheckFactory {
    CheckFactory::new(move |body| Ok(BuiltCheck::Unit(Box::new(CommentedOutCode::new(parse, body.required("message")?)))))
}

pub(super) fn checks(parse: ParseFragment) -> Vec<(String, CheckFactory)> {
    vec![
        ("swift-missing-docs".to_owned(), finder(docs::missing_docs)),
        ("swift-doc-summary".to_owned(), finder(documentation::doc_summary)),
        ("swift-empty-atclause".to_owned(), finder(documentation::empty_atclause)),
        ("swift-orphaned-doc-comment".to_owned(), finder(comments::orphaned_doc_comment)),
        ("swift-trailing-comment".to_owned(), finder(comments::trailing_comment)),
        ("swift-local-doc-comment".to_owned(), finder(comments::local_doc_comment)),
        ("swift-constructor-group".to_owned(), value_finder("{value}", documentation::constructor_group)),
        ("swift-import-sort".to_owned(), value_finder("{value}", documentation::import_sort)),
        ("swift-javadoc-method".to_owned(), value_finder("{value}", documentation::javadoc_method)),
        ("swift-commented-out-code".to_owned(), commented_out_code(parse)),
    ]
}
