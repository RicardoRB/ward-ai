//! Regular expression literals that do not compile.
use crate::domain::checks::jnodes::kid;
use crate::domain::checks::strings::literal_argument::{compiles, literal_flag};
use crate::domain::checks::finder_checks::TypedFind;
use ward_analysis_api::domain::types::FactKind;
use ward_analysis_engine::domain::rule::FactNeed;
use ward_analysis_engine::domain::check::{text, visits};
use ward_analysis_engine::domain::regex::Builtin;

/// The regular expression groups of the call: the delimiter after the literal and the rest of the call.
const DELIMITER_GROUP: usize = 3;

const REST_GROUP: usize = 4;

fn pattern(source: &str) -> Builtin {
    Builtin::new(source)
}

fn unescape(quoted: &str) -> String {
    let body = &quoted[1..quoted.len() - 1];
    let mut out = String::new();
    let mut chars = body.chars();
    while let Some(c) = chars.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        match chars.next() {
            Some('n') => out.push('\n'),
            Some('t') => out.push('\t'),
            Some(other) => out.push(other),
            None => out.push('\\'),
        }
    }
    out
}

/// What `invalid-regex-literal` reads.
#[must_use]
pub fn invalid_regex_need() -> FactNeed {
    FactNeed::of(&["expression"], &[FactKind::Call])
}

const REGEX_OWNERS: [&str; 2] = ["java.lang.String", "java.util.regex.Pattern"];

/// A call of a `String` or `Pattern` method that takes a regular expression, whose first argument
/// is a string literal that is not a valid one. A call of any other method of that name, or on a
/// receiver whose type is unknown, is not judged.
pub fn invalid_regex_literal() -> TypedFind {
    let call = pattern(
        "^(compile|matches|split|replaceAll|replaceFirst)\\((\"(?:[^\"\\\\]|\\\\.)*+\")\\s*+([,)])(.*)",
    );
    Box::new(move |root, types| {
        visits(root, &|k| k == "expression")
            .into_iter()
            .filter_map(|v| kid(v.node, "methodCall").map(|method| (v.node, method)))
            .filter(|(expression, method)| {
                types.call_target(&expression.span).is_some_and(|target| {
                    target
                        .declaring_type
                        .as_ref()
                        .is_some_and(|owner| REGEX_OWNERS.contains(&owner.name.as_str()))
                }) && call
                    .captures(&text(method))
                    .is_some_and(|found| {
                        !literal_flag(found.text(DELIMITER_GROUP), found.text(REST_GROUP))
                            && !compiles(&unescape(found.text(2)))
                    })
            })
            .map(|(_, method)| method.span)
            .collect()
    })
}
