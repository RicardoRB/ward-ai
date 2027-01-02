//! The factories of the Javadoc tag checks.
use super::typed::plain;
use crate::domain::checks::javadoc::javadoc_prose as prose;
use crate::domain::checks::javadoc::javadoc_tags as tags;
use std::collections::BTreeMap;
use ward_analysis_engine::application::rule::CheckFactory;

pub(super) fn checks() -> BTreeMap<String, CheckFactory> {
    BTreeMap::from([
        ("javadoc-tags-on-field".to_owned(), plain(tags::tags_on_field)),
        ("javadoc-tags-on-type".to_owned(), plain(tags::tags_on_type)),
        ("javadoc-tags-on-package".to_owned(), plain(tags::tags_on_package)),
        ("javadoc-param-order".to_owned(), plain(tags::param_order)),
        ("javadoc-unrecognised-tag".to_owned(), plain(tags::unrecognised_tag)),
        ("javadoc-exception-tag".to_owned(), plain(tags::exception_tag)),
        ("javadoc-url-in-see".to_owned(), plain(tags::url_in_see)),
        ("javadoc-block-tag-location".to_owned(), plain(tags::block_tag_location)),
        ("javadoc-malformed-inline-tag".to_owned(), plain(tags::malformed_inline_tag)),
        ("javadoc-escaped-entity".to_owned(), plain(tags::escaped_entity)),
        ("javadoc-unescaped-entity".to_owned(), plain(prose::unescaped_entity)),
        ("javadoc-invalid-throws".to_owned(), plain(prose::invalid_throws)),
    ])
}
