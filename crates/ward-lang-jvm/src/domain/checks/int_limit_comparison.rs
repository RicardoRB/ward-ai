//! A comparison of a value with `Integer.MIN_VALUE` or `Integer.MAX_VALUE` that is always true or
//! always false. When the value is a name declared `long`, `float` or `double`, or a cast to one
//! of them, the comparison is a real range check and is not reported.
use super::declared_types::declared_type;
use super::support::{FindBoxed, Hit};
use ward_analysis_engine::domain::check::{text, visits};
use ward_analysis_engine::domain::regex::JavaRegex;

const OPERATORS: [&str; 4] = ["'<'", "'>'", "'<='", "'>='"];

fn pattern(source: &str) -> JavaRegex {
    JavaRegex::new(source).unwrap_or_else(|error| panic!("invalid built-in pattern: {error}"))
}

/// The finder of the `int-limit-comparison` check.
pub fn int_limit_comparison() -> FindBoxed {
    let vacuous = pattern(
        "^(.+?)(?:>=Integer\\.MIN_VALUE|<Integer\\.MIN_VALUE|<=Integer\\.MAX_VALUE|>Integer\\.MAX_VALUE)$",
    );
    let wide = pattern("^(?:long|Long|float|Float|double|Double)$");
    let wide_cast = pattern("^\\((?:long|float|double)\\)");
    Box::new(move |root, _| {
        visits(root, &|kind| kind == "expression")
            .iter()
            .filter(|visit| {
                visit
                    .node
                    .children
                    .iter()
                    .any(|c| OPERATORS.contains(&c.kind.as_str()))
            })
            .filter(|visit| {
                let Some(found) = vacuous.captures(&text(visit.node)) else {
                    return false;
                };
                let operand = found.text(1);
                !wide_cast.is_match(operand)
                    && !wide.is_whole_match(&declared_type(operand, &visit.ancestors))
            })
            .map(|visit| Hit::at(visit.node.span))
            .collect()
    })
}
