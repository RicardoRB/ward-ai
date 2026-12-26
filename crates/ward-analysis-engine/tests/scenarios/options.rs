//! Typed options, exclude globs, the Java release and the loading of rule files.
use ward_analysis_api::domain::ir::AnalysisLanguage::{self, Java};
use ward_analysis_api::domain::ir::AnalysisSeverity;
use ward_analysis_engine::application::rule::{
    CheckRegistry, DeclarativeRuleMatcher, ModifierTables, NoModifierTables, RuleFile, RuleSource,
    load_rules, parse_modifier_table,
};
use ward_analysis_engine::application::selection::{RuleConfigFile, RuleSet};
use ward_analysis_engine::domain::rule::{
    OptionValue, RuleCapability, RuleDefinition, RuleOption, RuleOptionType, apply_options,
    exclude_glob,
};

const TYPED: &str = r#"
[[rules]]
id = "ward:java/typed"
language = "java"
capability = "syntax"
severity = "error"
category = "sizes"
presets = ["standard"]
min-java-release = 17
options.max = { type = "integer", min = 1, max = 10 }
options.ratio = { type = "number", min = 0, max = 1 }
options.flag = { type = "boolean" }
options.label = { type = "string", parameter = "name" }
options.pattern = { type = "regex" }
options.names = { type = "string-list" }
options.mode = { type = "enum", values = ["a", "b"] }
options.entries = { type = "table-list" }
options.java-release = { type = "integer", min = 1 }
body = '''
check = "forbidden-node"
kinds = ["x"]
message = "m"
max = 5
'''
"#;

fn typed() -> Vec<RuleDefinition> {
    RuleFile::read("rules/java.toml", TYPED).expect("typed rule")
}

fn resolve(config: &str) -> RuleSet {
    RuleSet::resolve(
        &RuleConfigFile::parse("ward-rules.toml", config),
        &typed(),
        &[],
    )
}

fn problems_of(table: &str) -> Vec<String> {
    let set = resolve(&format!("version = 1\n[rules.java.typed]\n{table}\n"));
    set.problems().to_vec()
}

#[test]
fn each_option_type_names_what_it_expected() {
    let prefix = "ward-rules.toml: [rules.java.typed] ";
    let expect = |table: &str, text: &str| {
        assert_eq!(problems_of(table), [format!("{prefix}{text}")], "{table}");
    };
    expect(
        "max = 11",
        "max: expected an integer between 1 and 10, got 11",
    );
    expect(
        "ratio = \"x\"",
        "ratio: expected a number between 0 and 1, got \"x\"",
    );
    expect("flag = 1", "flag: expected true or false, got 1");
    expect("label = 1", "label: expected a string, got 1");
    expect(
        "pattern = 1",
        "pattern: expected a regular expression string, got 1",
    );
    expect("names = [1]", "names: expected a list of strings, got [1]");
    expect(
        "names = \"a\"",
        "names: expected a list of strings, got \"a\"",
    );
    expect("mode = \"c\"", "mode: expected one of [a, b], got \"c\"");
    assert!(problems_of("pattern = \"(\"")[0].contains("expected a valid regular expression"));
}

#[test]
fn valid_values_are_written_into_the_body_and_a_missing_key_is_added() {
    let set = resolve(
        "version = 1\n[rules.java.typed]\nmax = 7\nratio = 0.5\nflag = true\nlabel = \"hi\"\n\
         names = [\"a\", \"b\"]\nmode = \"b\"\npattern = \"^a\"\nseverity = \"warning\"\n",
    );
    assert_eq!(set.problems(), Vec::<String>::new());
    let rule = &set.rules()[0];
    assert_eq!(rule.severity(), AnalysisSeverity::Warning);
    for line in [
        "max = 7",
        "ratio = 0.5",
        "flag = true",
        "name = \"hi\"",
        "names = [\"a\", \"b\"]",
        "mode = \"b\"",
        "pattern = \"^a\"",
    ] {
        assert!(rule.body().contains(line), "{line} in {}", rule.body());
    }
    let integer_for_number = resolve("version = 1\n[rules.java.typed]\nratio = 1\n");
    assert_eq!(integer_for_number.problems(), Vec::<String>::new());
}

#[test]
fn the_java_alias_of_the_lowest_version_is_the_same_key() {
    assert_eq!(typed()[0].min_target_version(), 17);
}

#[test]
fn exclude_paths_compile_globs_and_report_the_ones_that_cannot() {
    let set = resolve(
        "version = 1\n[rules.java.typed]\nexclude-paths = [\"src/**/gen/*.java\", \"{a,b}/?.java\"]\n",
    );
    assert_eq!(set.problems(), Vec::<String>::new());
    let (id, globs) = &set.exclude_paths()[0];
    assert_eq!(id, "ward:java/typed");
    assert!(globs[0].is_match("src/main/x/gen/A.java") && !globs[0].is_match("src/gen/x/A.java"));
    assert!(globs[1].is_match("b/c.java") && !globs[1].is_match("c/c.java"));
    let again = resolve(
        "version = 1\n[rules.java.typed]\nexclude-paths = [\"a\"]\nexclude-paths = [\"b\"]\n",
    );
    assert!(again.exclude_paths().len() <= 1);
    for (value, problem) in [
        ("[\"[a]\"]", "invalid glob \"[a]\""),
        ("[\"{a\"]", "invalid glob \"{a\""),
        ("[\"a}\"]", "invalid glob \"a}\""),
        ("5", "expected a list of glob strings, got 5"),
        ("[1]", "expected a list of glob strings, got [1]"),
    ] {
        let found = problems_of(&format!("exclude-paths = {value}"));
        assert_eq!(
            found,
            [format!(
                "ward-rules.toml: [rules.java.typed] exclude-paths: {problem}"
            )]
        );
    }
}

#[test]
fn a_glob_star_stays_in_a_directory_and_two_stars_cross_directories() {
    let star = exclude_glob("*.java").expect("glob");
    assert!(star.is_match("A.java") && !star.is_match("d/A.java"));
    let deep = exclude_glob("**/*.java").expect("glob");
    assert!(deep.is_match("d/e/A.java"));
    let dots = exclude_glob("a.b+c").expect("glob");
    assert!(dots.is_match("a.b+c") && !dots.is_match("aXb+c"));
}

fn one_line(body: &str) -> RuleDefinition {
    let options = ["a", "b", "c"].map(|name| RuleOption::new(name, RuleOptionType::String));
    RuleDefinition::new(
        "ward:java/pairs",
        [Java],
        RuleCapability::Syntax,
        AnalysisSeverity::Error,
        body,
    )
    .expect("rule")
    .with_metadata("", [], options)
}

fn text(value: &str) -> OptionValue {
    OptionValue::Text(value.to_owned())
}

fn apply(rule: &RuleDefinition, name: &str, value: OptionValue) -> Result<String, String> {
    apply_options(rule, &[(name.to_owned(), value)])
        .map(|tuned| tuned.body().to_owned())
        .map_err(|error| error.to_string())
}

#[test]
fn a_one_line_body_is_key_value_pairs() {
    let rule = one_line("a=1; b=2");
    assert_eq!(apply(&rule, "b", text("7")), Ok("a=1; b=7".to_owned()));
    assert_eq!(
        apply(&rule, "c", OptionValue::Integer(3)),
        Ok("a=1; b=2; c=3".to_owned())
    );
    let list = OptionValue::List(vec![text("x"), text("y")]);
    assert_eq!(apply(&rule, "a", list), Ok("a=x,y; b=2".to_owned()));
    assert_eq!(
        apply(&one_line(""), "a", OptionValue::Boolean(true)),
        Ok("a=true".to_owned())
    );
    assert_eq!(
        apply(&rule, "a", text("x;y")),
        Err("the value of 'a' must not contain ';'".to_owned())
    );
    assert_eq!(
        apply(&rule, "zzz", text("x")),
        Err("unknown option 'zzz' of ward:java/pairs".to_owned())
    );
}

#[test]
fn a_toml_body_replaces_the_line_of_the_key_and_keeps_line_endings() {
    let rule = one_line("check = \"x\"\na = 1\r\nb = 2\n");
    let body = apply(&rule, "a", text("q\"r")).expect("applied");
    assert_eq!(body, "check = \"x\"\na = \"q\\\"r\"\r\nb = 2\n");
    let added = apply(&rule, "c", OptionValue::Float(1.5)).expect("applied");
    assert!(added.ends_with("b = 2\nc = 1.5\n"), "{added}");
}

#[test]
fn files_that_cannot_be_used_are_skipped_whole_and_named() {
    let row = |id: &str, body: &str| {
        format!(
            "[[rules]]\nid = \"{id}\"\nlanguage = \"java\"\ncapability = \"syntax\"\nseverity = \"error\"\nbody = '''\n{body}'''\n"
        )
    };
    let source = |name: &str, text: String| RuleSource {
        name: name.to_owned(),
        text,
    };
    let good = "check = \"forbidden-node\"\nkinds = [\"x\"]\nmessage = \"m\"\n";
    let matcher = DeclarativeRuleMatcher::new(CheckRegistry::empty());
    let files = [
        source("ok.toml", row("ward:java/ok", good)),
        source("again.toml", row("ward:java/ok", good)),
        source(
            "unknown.toml",
            row("ward:java/u", "check = \"nope\"\nmessage = \"m\"\n"),
        ),
        source(
            "param.toml",
            row("ward:java/p", &format!("{good}bogus = 1\n")),
        ),
        source(
            "message.toml",
            row(
                "ward:java/m",
                "check = \"forbidden-node\"\nkinds = [\"x\"]\n",
            ),
        ),
        source(
            "regex.toml",
            row("ward:java/r", &format!("{good}text = \"(\"\n")),
        ),
        source(
            "implicit.toml",
            row(
                "ward:java/i",
                &format!("{good}implicit-ancestor-text = \"a\"\n"),
            ),
        ),
        source(
            "sources.toml",
            row("ward:java/s", &format!("{good}sources = \"weird\"\n")),
        ),
        source(
            "type.toml",
            row("ward:java/t", &format!("{good}text = 5\n")),
        ),
        source("body.toml", row("ward:java/b", "[[x\n")),
        source(
            "scope.toml",
            row("ward:java/c", &format!("{good}scope-text = \"(\"\n")),
        ),
        source("nocheck.toml", row("ward:java/n", "message = \"m\"\n")),
    ];
    let load = load_rules(&files, &matcher);
    assert_eq!(load.rules.len(), 1);
    assert_eq!(load.errors.len(), 11, "{:#?}", load.errors);
    let has = |needle: &str| load.errors.iter().any(|e| e.contains(needle));
    assert!(has(
        "Analysis rule id 'ward:java/ok' is defined more than once. Each rule needs its own id."
    ));
    assert!(has("unknown check 'nope'"));
    assert!(has("does not accept bogus"));
    assert!(has("'message' must be a string"));
    assert!(has("sources must be all, main, test, app, vue or implementation"));
    assert!(has("not valid TOML"));
}

#[test]
fn a_modifier_table_lists_kinds_and_the_texts_of_each_modifier() {
    let table = parse_modifier_table(
        "m.toml",
        "kinds = [\"modifier\"]\n[texts]\nvis = [\"a\", \"b\"]\n",
    )
    .expect("table");
    assert!(table.kinds().contains("modifier"));
    assert!(table.has(&["b".to_owned()], "vis"));
    assert!(!table.has(&["c".to_owned()], "vis"));
    assert!(table.has(&["final".to_owned()], "final"));
    for bad in [
        "[[",
        "kinds = 3\n",
        "kinds = [1]\n",
        "kinds = []\n[texts]\nv = 1\n",
    ] {
        assert!(parse_modifier_table("m.toml", bad).is_err(), "{bad}");
    }
    assert!(NoModifierTables.for_language(Java).kinds().is_empty());
}

#[test]
fn a_table_list_option_keeps_its_tables_and_rejects_other_shapes() {
    let set = resolve(
        "version = 1\n[rules.java.typed]\nentries = [{ name = \"a\", message = \"m\", paths = [\"x/**\"] }, { name = \"b\" }]\n",
    );
    assert!(set.problems().is_empty(), "{:?}", set.problems());
    let body = set.rules()[0].body().to_owned();
    assert!(
        body.contains("entries = [{ name = \"a\", message = \"m\", paths = [\"x/**\"] }, { name = \"b\" }]"),
        "{body}"
    );
    assert_eq!(
        problems_of("entries = [\"a\"]"),
        ["ward-rules.toml: [rules.java.typed] entries: expected a list of tables of strings or lists of strings, got [a]"]
    );
    assert_eq!(problems_of("entries = [{ name = 1 }]").len(), 1);
}

const GATED: &str = r#"
[[rules]]
id = "ward:python/gated"
language = "python"
capability = "syntax"
severity = "error"
min-target-version = "3.9"
body = '''
check = "forbidden-node"
kinds = ["x"]
message = "m"
'''
"#;

#[test]
fn a_rule_row_keeps_its_lowest_target_version_by_language() {
    let rules = RuleFile::read("rules/python.toml", GATED).expect("gated rule");
    assert_eq!(rules[0].min_target_version(), 309);
    let by_integer = GATED.replace("\"3.9\"", "11").replace("python", "java");
    assert_eq!(RuleFile::read("rules/java.toml", &by_integer).expect("java rule")[0].min_target_version(), 11);
    let wrong = GATED.replace("\"3.9\"", "\"soon\"");
    let error = RuleFile::read("rules/python.toml", &wrong).expect_err("not a version");
    assert!(error.to_string().contains("'min-target-version' must be a version"), "{error}");
}

#[test]
fn the_target_version_table_sets_a_version_per_language_and_names_its_problems() {
    let set = |text: &str| RuleSet::resolve(&RuleConfigFile::parse("ward-rules.toml", &format!("version = 1\n{text}")), &[], &[]);
    let ok = set("[target-version]\npython = \"3.9\"\njava = 17\ncsharp = \"9\"\nswift = \"5.9\"\n");
    assert!(ok.problems().is_empty(), "{:?}", ok.problems());
    assert_eq!(ok.target_version(AnalysisLanguage::Python), Some(309));
    assert_eq!(ok.target_version(Java), Some(17));
    assert_eq!(ok.target_version(AnalysisLanguage::CSharp), Some(9));
    assert_eq!(ok.target_version(AnalysisLanguage::Swift), Some(509));
    assert_eq!(ok.target_version(AnalysisLanguage::Rust), None);
    let bad = set("[target-version]\ncobol = 85\npython = \"newest\"\n");
    assert_eq!(bad.problems().len(), 2, "{:?}", bad.problems());
    assert!(bad.problems()[0].contains("[target-version] cobol: unknown language"), "{:?}", bad.problems());
    assert!(bad.problems()[1].contains("[target-version] python: expected a version"), "{:?}", bad.problems());
}
