//! The `cells.csv`, `jdks.csv` and `xcodes.csv` files of the matrices under `testdata/`.

use std::fs;

/// One data row; a column the row omits reads as empty, as a trailing empty column does.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Row(Vec<String>);

impl Row {
    /// The text of column `index`, or empty.
    pub fn col(&self, index: usize) -> &str {
        self.0.get(index).map_or("", String::as_str)
    }
}

/// The data rows of CSV `text`, without the header and blank lines. No field is quoted.
pub fn parse(text: &str) -> Vec<Row> {
    text.lines()
        .skip(1)
        .filter(|line| !line.trim().is_empty())
        .map(|line| Row(line.split(',').map(str::to_owned).collect()))
        .collect()
}

/// The rows of the CSV file `relative` under `testdata/`.
///
/// # Errors
/// When the file cannot be read.
pub fn load(relative: &str) -> std::io::Result<Vec<Row>> {
    let path = crate::testdata().join(relative);
    fs::read_to_string(&path).map(|text| parse(&text)).map_err(|e| crate::at(&path, &e))
}

/// The rows whose column `index` is exactly `wanted`; `wanted` is a value of the matrix (`17`,
/// `3.14`, `stable`), never a prefix.
pub fn with_value<'a>(rows: &'a [Row], index: usize, wanted: &str) -> Vec<&'a Row> {
    rows.iter().filter(|row| row.col(index) == wanted).collect()
}

/// The rows left after `fixture` (when set) names the fixture in column `index`; it may name
/// several, separated by commas, so one CI job runs a group of fixtures.
pub fn with_fixture<'a>(rows: Vec<&'a Row>, index: usize, fixture: Option<&str>) -> Vec<&'a Row> {
    rows.into_iter().filter(|row| fixture.is_none_or(|f| f.split(',').any(|one| row.col(index) == one))).collect()
}

/// The fixture `WARD_MATRIX_FIXTURE` limits a run to, if set.
pub fn fixture_filter() -> Option<String> {
    crate::selected("WARD_MATRIX_FIXTURE").filter(|f| !f.is_empty())
}

/// The distinct `(a, b)` pairs of two columns, in first-seen order: the cell groups of a workflow.
pub fn groups(rows: &[Row], a: usize, b: usize) -> Vec<(String, String)> {
    let mut seen: Vec<(String, String)> = Vec::new();
    for row in rows {
        let pair = (row.col(a).to_owned(), row.col(b).to_owned());
        if !seen.contains(&pair) {
            seen.push(pair);
        }
    }
    seen
}

#[cfg(test)]
mod tests {
    use super::*;

    const JAVA: &str = "jdk,buildtool,dsl,preset,fixture\n8,maven,,strict,\n17,gradle,kotlin,strict,kotlin-basic\n\n";

    #[test]
    fn a_fixture_filter_names_one_fixture_or_several_separated_by_commas() {
        let rows = parse("node,fixture\n22,vue\n22,svelte\n22,typescript\n");
        let names = |filter| with_fixture(rows.iter().collect(), 1, filter).iter().map(|row| row.col(1).to_owned()).collect::<Vec<_>>();
        assert_eq!(names(Some("vue,svelte")), ["vue", "svelte"]);
        assert_eq!(names(Some("svelte")), ["svelte"]);
        assert_eq!(names(Some("vu")), Vec::<String>::new());
        assert_eq!(names(None).len(), 3);
    }

    #[test]
    fn a_trailing_empty_column_and_an_omitted_one_both_read_as_empty() {
        let rows = parse("a,b,c\n1,2,\n3,4\n");
        assert_eq!((rows[0].col(2), rows[1].col(2)), ("", ""));
    }

    #[test]
    fn rows_skip_the_header_and_blank_lines() {
        let rows = parse(JAVA);
        assert_eq!(rows.len(), 2);
        assert_eq!((rows[1].col(1), rows[1].col(2), rows[1].col(4)), ("gradle", "kotlin", "kotlin-basic"));
    }

    #[test]
    fn selection_matches_a_whole_value_not_a_prefix() {
        let rows = parse("node,fixture\n22,a\n22.12,b\n24,c\n");
        assert_eq!(with_value(&rows, 0, "22").len(), 1);
        assert_eq!(with_fixture(with_value(&rows, 0, "22.12"), 1, Some("b")).len(), 1);
        assert!(with_fixture(with_value(&rows, 0, "22.12"), 1, Some("a")).is_empty());
    }

    #[test]
    fn groups_are_the_distinct_pairs_in_first_seen_order() {
        let rows = parse("node,fixture,preset\n24,vue,strict\n22,vue,strict\n24,vue,standard\n");
        assert_eq!(groups(&rows, 0, 1), [("24".to_owned(), "vue".to_owned()), ("22".to_owned(), "vue".to_owned())]);
    }
}
