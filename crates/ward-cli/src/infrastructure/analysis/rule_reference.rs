//! The rule reference of the website, generated from the rule catalog under `testdata/catalog` and
//! the bundled rule definitions: an index page with the pinned version of each tool, and one page
//! per catalog file with every row, its status per language and its counterparts per tool. The pages
//! are not committed: the website workflow writes them before Astro builds, with
//! `WARD_RULES_REFERENCE_WRITE=1 cargo test -p ward-cli --lib rule_reference`.

use super::rule_catalog::{bundled_catalog, load};
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use toml::{Table, Value};
use ward_analysis_api::domain::ir::AnalysisLanguage;
use ward_analysis_engine::domain::language::{all as all_languages, key};
use ward_analysis_engine::domain::rule::{RuleDefinition, RulePreset};

const INDEX: &str = "reference/rules.mdx";
const PAGES: &str = "reference/rules/";
const GENERATED: &str = "{/* Generated from the rule catalog by the rule_reference test of ward-cli. Do not edit by hand. */}";
const ISSUES: &str = "https://github.com/RicardoRB/ward-ai/issues/";
const EXAMPLE_FILES: [&str; 3] = ["rules-examples/java.toml", "rules-examples/python.toml", "rules-examples/scopes.toml"];

/// The tool keys of the catalog with their display names, in the order the pages list them.
const TOOLS: [(&str, &str); 28] = [
    ("checkstyle", "Checkstyle"),
    ("pmd", "PMD"),
    ("spotbugs", "SpotBugs"),
    ("errorprone", "Error Prone"),
    ("nullaway", "NullAway"),
    ("eslint", "ESLint"),
    ("typescript-eslint", "typescript-eslint"),
    ("angular-eslint", "angular-eslint"),
    ("biome", "Biome"),
    ("ruff", "Ruff"),
    ("pylint", "Pylint"),
    ("swiftlint", "SwiftLint"),
    ("detekt", "detekt"),
    ("ktlint", "ktlint"),
    ("android-lint", "Android Lint"),
    ("knip", "knip"),
    ("vulture", "vulture"),
    ("periphery", "Periphery"),
    ("cpd", "PMD CPD"),
    ("jscpd", "jscpd"),
    ("gitleaks", "Gitleaks"),
    ("spectral", "Spectral"),
    ("oasdiff", "oasdiff"),
    ("clippy", "Clippy"),
    ("rustc", "rustc"),
    ("dotnet-analyzers", ".NET analyzers (CA)"),
    ("dotnet-code-style", ".NET code style (IDE)"),
    ("stylecop", "StyleCop.Analyzers"),
];

/// The keys of a catalog row that are not tools.
const RESERVED: [&str; 10] = ["name", "category", "presets", "scope", "cwe", "sources", "status", "issues", "not-applicable", "ids"];

/// The status of a row in one language.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Status {
    Implemented,
    Planned(String),
    NotApplicable,
}

/// One rule concept of the catalog.
#[derive(Debug)]
struct Row {
    name: String,
    category: String,
    statuses: BTreeMap<AnalysisLanguage, Status>,
    ids: BTreeMap<AnalysisLanguage, String>,
    counterparts: BTreeMap<String, Vec<String>>,
    page: String,
    text: bool,
    cwe: Vec<String>,
    sources: Vec<String>,
}

impl Row {
    fn status(&self, language: AnalysisLanguage) -> &Status {
        self.statuses.get(&language).unwrap_or(&Status::NotApplicable)
    }

    fn id_for(&self, language: AnalysisLanguage) -> String {
        self.ids.get(&language).cloned().unwrap_or_else(|| format!("ward:{}/{}", key(language), self.name))
    }

    /// A breaking-change rule of the OpenAPI diff compares two documents and has no definition.
    fn breaking(&self) -> bool {
        self.counterparts.contains_key("oasdiff")
    }
}

fn testdata() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testdata")
}

fn docs() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../website/src/content/docs")
}

fn read(path: &Path) -> String {
    fs::read_to_string(path).unwrap_or_else(|error| panic!("{}: {error}", path.display()))
}

fn table(text: &str, source: &str) -> Table {
    text.parse::<Table>().unwrap_or_else(|error| panic!("catalog file '{source}' is not valid TOML: {error}"))
}

fn language(name: &str, source: &str) -> AnalysisLanguage {
    ward_analysis_engine::domain::language::by_key(name)
        .unwrap_or_else(|| panic!("catalog file '{source}': '{name}' is not an engine language"))
}

fn strings(value: Option<&Value>, what: &str) -> Vec<String> {
    value.map_or_else(Vec::new, |value| {
        value
            .as_array()
            .unwrap_or_else(|| panic!("'{what}' must be a list of strings"))
            .iter()
            .map(|item| item.as_str().unwrap_or_else(|| panic!("'{what}' must be a list of strings")).to_owned())
            .collect()
    })
}

/// The status and issue of a status value: `"implemented"` or `{ status, issue }`.
fn entry(value: &Value, issue: Option<&Value>, source: &str, name: &str) -> Status {
    let (status, issue) = match value {
        Value::String(status) => (status.as_str(), issue.and_then(Value::as_str).unwrap_or_default()),
        Value::Table(entry) => (
            entry.get("status").and_then(Value::as_str).unwrap_or_default(),
            entry.get("issue").and_then(Value::as_str).unwrap_or_default(),
        ),
        _ => panic!("'{source}', row '{name}' must be a status text or {{ status, issue }}"),
    };
    match status {
        "implemented" => Status::Implemented,
        "not-applicable" => Status::NotApplicable,
        "planned" if issue.starts_with('#') => Status::Planned(issue.to_owned()),
        _ => panic!("'{source}', row '{name}' has an unknown status or a planned status without its issue"),
    }
}

/// The statuses of the rows of catalog file `stem`, read from `catalog/status/<language>/<stem>.toml`.
fn status_files(stem: &str) -> BTreeMap<String, BTreeMap<AnalysisLanguage, Status>> {
    let mut rows: BTreeMap<String, BTreeMap<AnalysisLanguage, Status>> = BTreeMap::new();
    for language in all_languages() {
        let path = testdata().join(format!("catalog/status/{}/{stem}.toml", key(language)));
        if !path.is_file() {
            continue;
        }
        let source = path.display().to_string();
        for (name, value) in table(&read(&path), &source) {
            let status = entry(&value, None, &source, &name);
            rows.entry(name).or_default().insert(language, status);
        }
    }
    rows
}

/// The rows of one catalog file, with the statuses its status files give.
fn parse(source: &str, text: &str, external: &BTreeMap<String, BTreeMap<AnalysisLanguage, Status>>) -> Vec<Row> {
    let page = source.rsplit('/').next().unwrap_or(source).trim_end_matches(".toml").to_owned();
    let rules = table(text, source).remove("rule").map_or_else(Vec::new, |rules| rules.as_array().cloned().unwrap_or_default());
    rules
        .iter()
        .map(|rule| row(source, &page, rule.as_table().unwrap_or_else(|| panic!("'{source}': a rule must be a table")), external))
        .collect()
}

fn row(source: &str, page: &str, rule: &Table, external: &BTreeMap<String, BTreeMap<AnalysisLanguage, Status>>) -> Row {
    let name = rule.get("name").and_then(Value::as_str).unwrap_or_else(|| panic!("'{source}': a rule has no name")).to_owned();
    let empty = Table::new();
    let issues = rule.get("issues").and_then(Value::as_table).unwrap_or(&empty);
    let mut statuses = BTreeMap::new();
    for (lang, value) in rule.get("status").and_then(Value::as_table).unwrap_or(&empty) {
        statuses.insert(language(lang, source), entry(value, issues.get(lang), source, &name));
    }
    for (lang, status) in external.get(&name).into_iter().flatten() {
        assert!(statuses.insert(*lang, status.clone()).is_none(), "'{source}', rule '{name}': the status of {} is in the row and in a status file", key(*lang));
    }
    let ids = rule
        .get("ids")
        .and_then(Value::as_table)
        .unwrap_or(&empty)
        .iter()
        .map(|(lang, id)| (language(lang, source), id.as_str().unwrap_or_default().to_owned()))
        .collect();
    let mut counterparts = BTreeMap::new();
    for (field, value) in rule {
        if TOOLS.iter().any(|(tool, _)| tool == field) {
            counterparts.insert(field.clone(), strings(Some(value), field));
        } else {
            assert!(RESERVED.contains(&field.as_str()), "'{source}', rule '{name}': unknown key '{field}'");
        }
    }
    Row {
        category: rule.get("category").and_then(Value::as_str).unwrap_or_default().to_owned(),
        statuses,
        ids,
        counterparts,
        page: page.to_owned(),
        text: rule.contains_key("scope"),
        cwe: strings(rule.get("cwe"), "cwe"),
        sources: strings(rule.get("sources"), "sources"),
        name,
    }
}

/// Every row of the catalog files that `catalog/files.txt` lists, in that order.
fn catalog() -> Vec<Row> {
    read(&testdata().join("catalog/files.txt"))
        .lines()
        .filter(|line| !line.trim().is_empty())
        .flat_map(|stem| {
            let source = format!("catalog/{stem}.toml");
            parse(&source, &read(&testdata().join(&source)), &status_files(stem))
        })
        .collect()
}

/// The bundled rules and the documentation examples, which catalog rows may also describe.
fn definitions() -> Vec<RuleDefinition> {
    let (mut rules, errors) = bundled_catalog();
    assert!(errors.is_empty(), "{errors:?}");
    let examples: Vec<(String, String)> = EXAMPLE_FILES.iter().map(|name| ((*name).to_owned(), read(&testdata().join(name)))).collect();
    let files: Vec<(&str, &str)> = examples.iter().map(|(name, text)| (name.as_str(), text.as_str())).collect();
    let (more, errors) = load(&files);
    assert!(errors.is_empty(), "{errors:?}");
    rules.extend(more);
    rules
}

/// The pinned version of `tool`: the version in the name of its `catalog/upstream/<tool>-<version>.txt`.
fn version(tool: &str) -> String {
    let mut names: Vec<String> = fs::read_dir(testdata().join("catalog/upstream"))
        .expect("upstream lists")
        .map(|entry| entry.expect("entry").file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    names
        .iter()
        .find_map(|name| {
            let (stem, version) = name.strip_suffix(".txt")?.rsplit_once('-')?;
            let pinned = version.starts_with(|c: char| c.is_ascii_digit()) && version.chars().all(|c| c.is_ascii_digit() || c == '.');
            (pinned && stem == tool).then(|| version.to_owned())
        })
        .unwrap_or_else(|| panic!("no pinned list for {tool}"))
}

fn counterparts(row: &Row) -> String {
    let mut parts = Vec::new();
    for (tool, display) in TOOLS {
        let rules = row.counterparts.get(tool).map(Vec::as_slice).unwrap_or_default();
        if !rules.is_empty() {
            let codes: Vec<String> = rules.iter().map(|rule| format!("`{}`", rule.replace('|', "\\|"))).collect();
            parts.push(format!("{display} {}", codes.join(", ")));
        }
    }
    if !row.cwe.is_empty() {
        parts.push(row.cwe.join(", "));
    }
    if !row.sources.is_empty() {
        let links: Vec<String> = row.sources.iter().enumerate().map(|(index, url)| format!("[{}]({url})", index + 1)).collect();
        parts.push(format!("sources {}", links.join(" ")));
    }
    if parts.is_empty() { "none".to_owned() } else { parts.join("; ") }
}

fn cell(status: &Status) -> String {
    match status {
        Status::Implemented => "implemented".to_owned(),
        Status::Planned(issue) => format!("[{issue}]({ISSUES}{})", &issue[1..]),
        Status::NotApplicable => "n/a".to_owned(),
    }
}

fn category(row: &Row, definitions: &[RuleDefinition]) -> String {
    if !row.category.is_empty() {
        return row.category.clone();
    }
    definitions
        .iter()
        .find(|rule| rule.languages().iter().any(|language| rule.id() == row.id_for(*language)))
        .map(|rule| rule.category().to_owned())
        .unwrap_or_default()
}

fn file_row(row: &Row, definitions: &[RuleDefinition]) -> String {
    let mut cells = vec![format!("| `{}`", row.name), category(row, definitions)];
    cells.extend(all_languages().into_iter().map(|language| cell(row.status(language))));
    cells.push(format!("{} |", counterparts(row)));
    cells.join(" | ")
}

fn file_header() -> [String; 2] {
    let mut header = vec!["Rule".to_owned(), "Category".to_owned()];
    header.extend(all_languages().into_iter().map(|language| key(language).to_owned()));
    header.push("Counterparts".to_owned());
    let separator = format!("|{}", "---|".repeat(header.len()));
    [format!("| {} |", header.join(" | ")), separator]
}

fn implemented_row(row: &Row, language: AnalysisLanguage, definitions: &[RuleDefinition]) -> String {
    let id = row.id_for(language);
    if row.breaking() {
        return format!("| `{id}` | {} | none (compares two documents in openapi-diff and openapi-compat) | none | {} |", row.category, counterparts(row));
    }
    let rule = definitions.iter().find(|rule| rule.id() == id).unwrap_or_else(|| panic!("no rule definition for {id}"));
    let presets: Vec<&str> = rule.presets().iter().map(|preset: &RulePreset| preset.key()).collect();
    let options: Vec<String> = rule.options().iter().map(|option| format!("`{}`", option.name())).collect();
    let options = if options.is_empty() { "none".to_owned() } else { options.join(", ") };
    format!("| `{}` | {} | {} | {options} | {} |", rule.id(), rule.category(), presets.join(", "), counterparts(row))
}

fn front_matter(title: &str, description: &str) -> Vec<String> {
    ["---".to_owned(), format!("title: {title}"), format!("description: {description}"), "---".to_owned(), String::new()].into()
}

fn index(pages: &[String]) -> String {
    let mut lines = front_matter("Rule reference", "Every Ward rule, the rules it replaces in other tools, and what is planned.");
    lines.push(GENERATED.to_owned());
    lines.push(String::new());
    lines.push(format!(
        "One catalog maps every rule of the tools that Ward replaces to a Ward rule, or lists it as out of scope with a reason. \
         A rule is `implemented` when a rule definition ships for the language, `planned` when a later step of roadmap \
         [#306]({ISSUES}306) or [#348]({ISSUES}348) implements it, and `n/a` when the concept does not apply to the language."
    ));
    lines.extend(["", "## Tools", "", "| Tool | Pinned version |", "|---|---|"].map(str::to_owned));
    lines.extend(TOOLS.iter().map(|(tool, display)| format!("| {display} | {} |", version(tool))));
    lines.extend(["", "## Catalog pages", "", "Each page lists the rules of one catalog file, the Ward rules implemented for them, and", "their counterparts in each tool.", ""].map(str::to_owned));
    lines.extend(pages.iter().map(|name| format!("- [{name}](/reference/rules/{name}/)")));
    lines.join("\n") + "\n"
}

fn file_page(name: &str, rows: &[&Row], definitions: &[RuleDefinition]) -> String {
    let mut lines = front_matter(name, &format!("Rules of the catalog file {name} and their counterparts."));
    lines.extend([GENERATED.to_owned(), String::new(), "[Rule reference](/reference/rules/)".to_owned(), String::new()]);
    lines.extend(file_header());
    lines.extend(rows.iter().map(|row| file_row(row, definitions)));
    let implemented: Vec<String> = rows
        .iter()
        .flat_map(|row| {
            all_languages()
                .into_iter()
                .filter(|language| *row.status(*language) == Status::Implemented)
                .map(|language| implemented_row(row, language, definitions))
        })
        .collect();
    if !implemented.is_empty() {
        lines.extend(["", "## Implemented rules", "", "| Rule | Category | Presets | Options | Counterparts |", "|---|---|---|---|---|"].map(str::to_owned));
        lines.extend(implemented);
    }
    lines.join("\n") + "\n"
}

/// Every page, keyed by its path under `website/src/content/docs`, in catalog order.
fn pages(rows: &[Row], definitions: &[RuleDefinition]) -> Vec<(String, String)> {
    let mut names: Vec<String> = Vec::new();
    let mut by_page: BTreeMap<&str, Vec<&Row>> = BTreeMap::new();
    for row in rows.iter().filter(|row| !row.text) {
        if !names.contains(&row.page) {
            names.push(row.page.clone());
        }
        by_page.entry(row.page.as_str()).or_default().push(row);
    }
    let mut pages = vec![(INDEX.to_owned(), index(&names))];
    pages.extend(names.iter().map(|name| (format!("{PAGES}{name}.mdx"), file_page(name, &by_page[name.as_str()], definitions))));
    pages
}

#[test]
fn every_catalog_file_has_a_generated_page() {
    let pages = pages(&catalog(), &definitions());
    assert_eq!(pages[0].0, INDEX);
    assert!(pages.len() > 1);
    let index = &pages[0].1;
    assert!(pages[1..].iter().all(|(path, _)| index.contains(&format!("(/{}/)", path.trim_end_matches(".mdx")))));
}

#[test]
fn a_changed_catalog_changes_the_generated_pages() {
    let definitions = definitions();
    let mut rows = catalog();
    let before = pages(&rows, &definitions);
    let added = "[[rule]]\nname = \"brand-new-rule\"\ncategory = \"sizes\"\nstatus = { java = \"planned\" }\nissues = { java = \"#284\" }\n";
    rows.extend(parse("catalog/checkstyle-sizes.toml", added, &BTreeMap::new()));
    let after = pages(&rows, &definitions);
    let sizes = after.iter().find(|(path, _)| path == "reference/rules/checkstyle-sizes.mdx").expect("page");
    assert!(sizes.1.contains("| `brand-new-rule` | sizes | [#284](https://github.com/RicardoRB/ward-ai/issues/284) |"));
    assert_ne!(before, after);
}

#[test]
fn write_the_pages_when_asked() {
    if std::env::var_os("WARD_RULES_REFERENCE_WRITE").is_none() {
        return;
    }
    let pages = pages(&catalog(), &definitions());
    let folder = docs().join(PAGES);
    if folder.is_dir() {
        for stale in fs::read_dir(&folder).expect("pages") {
            let path = stale.expect("entry").path();
            let generated = format!("{PAGES}{}", path.file_name().unwrap_or_default().to_string_lossy());
            if !pages.iter().any(|(page, _)| *page == generated) {
                fs::remove_file(&path).expect("stale page");
            }
        }
    }
    for (page, text) in &pages {
        let file = docs().join(page);
        fs::create_dir_all(file.parent().expect("folder")).expect("folder");
        fs::write(&file, text).expect("page");
    }
    assert!(docs().join(INDEX).is_file());
}
