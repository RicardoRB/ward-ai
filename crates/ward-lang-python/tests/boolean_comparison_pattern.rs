//! The pattern of `ward:python/simplify-boolean-expression` has a lookahead that only makes it fail
//! earlier: it finds what the pattern without it finds.
use std::fmt::Write;
use ward_analysis_engine::domain::regex::JavaRegex;

const RULES: &str = include_str!("../resources/rules/python/checkstyle.toml");
const RULE: &str = "ward:python/simplify-boolean-expression";
const LOOKAHEAD: &str = r"(?=\w{1,60}(?!\w)\s{0,3}(?:==|!=)\s*(?:True|False)\b)";

fn shipped_pattern() -> String {
    let file: toml::Table = toml::from_str(RULES).expect("rule file");
    let rules = file["rules"].as_array().expect("rules");
    let rule = rules
        .iter()
        .find(|rule| rule["id"].as_str() == Some(RULE))
        .expect("the rule");
    let body: toml::Table = toml::from_str(rule["body"].as_str().expect("body")).expect("body");
    body["pattern"].as_str().expect("pattern").to_owned()
}

/// The pattern as it was, without the lookahead.
fn previous_pattern() -> String {
    let mut capitalised = String::from(r"(?<![A-Z]\.)(?<![A-Z]\w\.)");
    for length in 2..=60 {
        write!(capitalised, r"(?<![A-Z]\w{{{length}}}\.)").expect("write");
    }
    [
        r"(?:(?<=\s{4})(==|!=)\s*(True|False)\b",
        r"|(?<![\w\s])\s{0,3}(==|!=)\s*(True|False)\b",
        r"|(?<!\w)",
        &capitalised,
        r"\w{1,60}(?!\w)\s{0,3}(==|!=)\s*(True|False)\b",
        r"|(?<=\w{61})\s{0,3}(==|!=)\s*(True|False)\b)",
        r"|\b(True|False)\s*(==|!=)",
    ]
    .concat()
}

fn lines() -> Vec<String> {
    let mut lines: Vec<String> = [
        // Four or more spaces before the operator, and fewer.
        "x    == True",
        "x        != False",
        "    == True",
        "x    == Truee",
        "x    = True",
        // An operator after a character that is neither a word character nor a space.
        "f() == True",
        "a] != False",
        "(a)   == True",
        "a[0] == Truex",
        ") == 1",
        // True or False first.
        "True == x",
        "False != x",
        "True==x",
        "Truee == x",
        "True_ == x",
        "xTrue == x",
        "True = x",
        // The word after the comparison.
        "x == Truee",
        "x == True_",
        "x == False1",
        "x == None",
        "x == true",
        // No spaces, nothing after, several matches.
        "x==True",
        "x!=False",
        "x ==",
        "x == ",
        "==",
        "a == True and b != False or True == c",
        "a == True, Model.b == True, c == False",
        // Letters outside ASCII.
        "é == True",
        "café == True",
        "Éa.flag == True",
        "A.é == True",
        "é.flag != False",
        "x == Trueé",
    ]
    .iter()
    .map(|line| (*line).to_owned())
    .collect();
    for spaces in 0..=5 {
        let gap = " ".repeat(spaces);
        lines.push(format!("flag{gap}== True"));
        lines.push(format!("flag{gap}!= False{gap}"));
        lines.push(format!("){gap}== True"));
        lines.push(format!("flag\t{gap}== True"));
        lines.push(format!("flag{gap}\t!=\tFalse"));
        lines.push(format!("model.flag{gap}== True"));
    }
    for length in [1, 2, 59, 60, 61, 62, 63, 130] {
        let word = "a".repeat(length);
        lines.push(format!("{word} == True"));
        lines.push(format!("{word}!=False"));
        lines.push(format!("A{word} == True"));
        lines.push(format!("x.{word}   == True"));
        lines.push(format!("{word} == Truee"));
    }
    // Each length of the lookbehinds, one beyond the last, and the same without a capital.
    for length in 0..=62 {
        let rest = "o".repeat(length);
        lines.push(format!("M{rest}.flag == True"));
        lines.push(format!("m{rest}.flag == True"));
        lines.push(format!("M{rest}.flag != False and M{rest}.other == x"));
    }
    lines
}

fn matches(pattern: &JavaRegex, line: &str) -> Vec<(usize, usize)> {
    pattern.find_all(line)
}

#[test]
fn the_shipped_pattern_finds_what_the_previous_one_found() {
    let shipped = shipped_pattern();
    assert_eq!(shipped.matches(LOOKAHEAD).count(), 1);
    assert_eq!(shipped.replace(LOOKAHEAD, ""), previous_pattern());
    let shipped = JavaRegex::new(&shipped).expect("shipped");
    let previous = JavaRegex::new(&previous_pattern()).expect("previous");
    let mut found = 0;
    for line in lines() {
        let expected = matches(&previous, &line);
        assert_eq!(matches(&shipped, &line), expected, "{line:?}");
        assert!(previous.captures_all_within(&line).is_some(), "{line:?}");
        assert!(shipped.captures_all_within(&line).is_some(), "{line:?}");
        found += expected.len();
    }
    assert!(found > 0);
}

#[test]
fn every_branch_reports_some_lines_and_passes_others() {
    let shipped = JavaRegex::new(&shipped_pattern()).expect("shipped");
    let long = "a".repeat(61);
    for reported in [
        "x    == True",
        "f() == True",
        "model.flag == True",
        "flag==False",
        &format!("{long} == True"),
        &format!("M{}.flag == True", "o".repeat(61)),
        "True == x",
    ] {
        assert!(shipped.is_match(reported), "{reported:?}");
    }
    for passed in [
        "x    == Truee",
        "f() == Truex",
        "Model.flag == True",
        "M.flag == True",
        &format!("M{}.flag == True", "o".repeat(60)),
        "flag == Truee",
        &format!("{long} == True_"),
        "Truee == x",
    ] {
        assert!(!shipped.is_match(passed), "{passed:?}");
    }
}
