//! The checks on doc comments.
use super::factories::{lint};
use crate::domain::lints::{doc_lists, doc_markup, doc_sections, doc_tests, docs};
use ward_analysis_engine::application::rule::{CheckFactory};

pub(super) fn checks() -> Vec<(String, CheckFactory)> {
    vec![
        ("rust-unused-doc-comments".to_owned(), lint(docs::unused)),
        ("rust-missing-safety-doc".to_owned(), lint(doc_sections::missing_safety_doc)),
        ("rust-missing-errors-doc".to_owned(), lint(doc_sections::missing_errors_doc)),
        ("rust-missing-panics-doc".to_owned(), lint(doc_sections::missing_panics_doc)),
        ("rust-unnecessary-safety-doc".to_owned(), lint(doc_sections::unnecessary_safety_doc)),
        ("rust-empty-line-after-doc-comments".to_owned(), lint(doc_sections::empty_line_after_doc_comments)),
        ("rust-empty-line-after-outer-attr".to_owned(), lint(doc_sections::empty_line_after_outer_attr)),
        ("rust-empty-docs".to_owned(), lint(doc_sections::empty_docs)),
        ("rust-too-long-first-doc-paragraph".to_owned(), lint(doc_sections::too_long_first_doc_paragraph)),
        ("rust-doc-paragraphs-missing-punctuation".to_owned(), lint(doc_sections::doc_paragraphs_missing_punctuation)),
        ("rust-doc-lazy-continuation".to_owned(), lint(doc_lists::doc_lazy_continuation)),
        ("rust-doc-overindented-list-items".to_owned(), lint(doc_lists::doc_overindented_list_items)),
        ("rust-test-attr-in-doctest".to_owned(), lint(doc_tests::test_attr_in_doctest)),
        ("rust-doc-broken-link".to_owned(), lint(doc_markup::doc_broken_link)),
        ("rust-doc-suspicious-footnotes".to_owned(), lint(doc_markup::doc_suspicious_footnotes)),
        ("rust-doc-markdown".to_owned(), lint(doc_markup::doc_markdown)),
        ("rust-doc-link-code".to_owned(), lint(doc_markup::doc_link_code)),
    ]
}
