//! The factories of the layout and ordering checks.

use crate::domain::checks::braces;
use crate::domain::checks::file_names;
use crate::domain::checks::import_order;
use crate::domain::checks::readonly_members;
use crate::domain::checks::recursion;
use crate::domain::checks::layout::{
    self, Finder, SpanCheck,
};
use crate::domain::checks::npath::NPathCheck;
use crate::domain::checks::ordering::{self, BooleanComplexityCheck};
use std::collections::BTreeMap;
use ward_analysis_engine::application::rule::{BodyError, BuiltCheck, CheckFactory, RuleBody};

/// The checks that report the spans a finder returns, by name.
const FINDERS: [(&str, Finder); 22] = [
    ("node-newline-at-end-of-file", layout::newline_at_end_of_file),
    ("node-line-ending", layout::line_ending),
    ("node-trailing-comment", layout::trailing_comment),
    ("node-array-trailing-comma", layout::array_trailing_comma),
    ("node-no-self-import", layout::self_import),
    ("node-modified-control-variable", ordering::modified_control_variable),
    ("node-prefer-for-of", ordering::prefer_for_of),
    ("node-fall-through", ordering::fall_through),
    ("node-sort-keys", ordering::sort_keys),
    ("node-sort-vars", ordering::sort_vars),
    ("node-declaration-order", ordering::declaration_order),
    ("node-inner-assignment", ordering::inner_assignment),
    ("node-no-document-import-in-page", layout::document_import_outside_document),
    ("node-import-order", import_order::import_order),
    ("node-custom-import-order", import_order::custom_import_order),
    ("node-prefer-readonly", readonly_members::unreassigned_private_members),
    ("node-no-parameters-only-used-in-recursion", recursion::parameters_only_used_in_recursion),
    ("node-left-curly", braces::left_curly),
    ("node-right-curly", braces::right_curly),
    ("node-decorator-shares-line", braces::decorator_shares_line),
    ("node-decorator-alone-on-line", braces::decorator_alone_on_line),
    ("node-filenaming-convention", file_names::filenaming_convention),
];

fn finder(find: Finder) -> CheckFactory {
    CheckFactory::new(move |body: &RuleBody| {
        Ok(BuiltCheck::Unit(Box::new(SpanCheck::new(find, body.required("message")?))))
    })
}

fn boolean_complexity(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    Ok(BuiltCheck::Unit(Box::new(BooleanComplexityCheck::new(
        body.integer("max")?,
        body.required("message")?,
    ))))
}

fn npath(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    Ok(BuiltCheck::Unit(Box::new(NPathCheck::new(body.integer("max")?, body.required("message")?))))
}

/// The checks of this family by name.
pub(super) fn checks() -> BTreeMap<String, CheckFactory> {
    let mut all: BTreeMap<String, CheckFactory> =
        FINDERS.iter().map(|(name, find)| ((*name).to_owned(), finder(*find))).collect();
    all.insert("node-boolean-expression-complexity".to_owned(), CheckFactory::new(boolean_complexity));
    all.insert("node-npath".to_owned(), CheckFactory::new(npath));
    all
}
