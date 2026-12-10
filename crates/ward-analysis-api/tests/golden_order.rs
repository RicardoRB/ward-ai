//! The order of findings equals `AnalysisFindingOrder`, as the Java run of the same findings.

mod common;

use ward_analysis_api::domain::ir::{
    AnalysisFinding, AnalysisSeverity, FindingDetail, finding_order, sorted_distinct,
};

fn finding(line: &str) -> AnalysisFinding {
    let w: Vec<&str> = line.splitn(6, ' ').collect();
    let number = |word: &str| (word != "-").then(|| word.parse::<usize>().unwrap());
    let position = number(w[2]).zip(number(w[3]));
    let detail = FindingDetail {
        rule_id: w[4].to_owned(),
        severity: AnalysisSeverity::Error,
        message: w[5].to_owned(),
    };
    AnalysisFinding::new(detail, (w[1] != "-").then(|| w[1].to_owned()), position).unwrap()
}

/// The input index of each picked finding; `picked` is a subsequence of the sorted findings, so a
/// finding equal to an earlier one is told apart by walking the sorted indices forward.
fn indices(all: &[AnalysisFinding], sorted: &[usize], picked: &[AnalysisFinding]) -> String {
    let mut cursor = 0;
    let mut at = Vec::new();
    for found in picked {
        while all[sorted[cursor]] != *found {
            cursor += 1;
        }
        at.push(sorted[cursor].to_string());
        cursor += 1;
    }
    at.join(" ")
}

fn run(lines: &[String]) -> String {
    let all: Vec<AnalysisFinding> = lines.iter().map(|line| finding(line)).collect();
    let mut sorted: Vec<usize> = (0..all.len()).collect();
    sorted.sort_by(|a, b| finding_order(&all[*a], &all[*b]));
    let in_order: Vec<AnalysisFinding> = sorted.iter().map(|&i| all[i].clone()).collect();
    let numbers: Vec<String> = sorted.iter().map(ToString::to_string).collect();
    format!(
        "sorted {}\ndistinct {}\n",
        numbers.join(" "),
        indices(&all, &sorted, &sorted_distinct(&in_order))
    )
}

#[test]
fn finding_order_equals_the_java_order() {
    common::check("order", run);
}
