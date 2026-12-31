//! The rule reference of the website, generated from the rule catalog under `testdata/catalog` and
//! the bundled rule definitions: an index page with the pinned version of each tool, and one page
//! per catalog file with every row, its status per language and its counterparts per tool. The pages
//! are not committed: the website workflow writes them before Astro builds, with
//! `WARD_RULES_REFERENCE_WRITE=1 cargo test -p ward-cli --lib rule_reference`.

use super::bundled_toolkit;
use super::rule_catalog::{bundled_catalog, load};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};
use toml::{Table, Value};
use ward_analysis_api::domain::ir::AnalysisLanguage;
use ward_analysis_engine::application::rule::RuleBody;
use ward_analysis_engine::domain::language::{all as all_languages, key};
use ward_analysis_engine::domain::rule::{RuleCapability, RuleDefinition, RulePreset};

const INDEX: &str = "reference/rules.mdx";
const PAGES: &str = "reference/rules/";
const GENERATED: &str = "{/* Generated from the rule catalog by the rule_reference test of ward-cli. Do not edit by hand. */}";
const ISSUES: &str = "https://github.com/RicardoRB/ward-ai/issues/";
const EXAMPLE_FILES: [&str; 3] = ["rules-examples/java.toml", "rules-examples/python.toml", "rules-examples/scopes.toml"];

/// The tool keys of the catalog with their display names, in the order the pages list them.
pub(super) const TOOLS: [(&str, &str); 28] = [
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
pub(super) enum Status {
    Implemented,
    Planned(String),
    NotApplicable,
}

/// The reason of a language that a row does not mention.
pub(super) const UNLISTED_REASON: &str = "no rule of a tool in the roadmaps covers it in this language";

/// A status as a catalog or status file writes it: the status text and the issue of a planned row.
pub(super) type Entry = (String, String);

/// The status lines of the status files of one catalog file, by row name and language.
pub(super) type Statuses = BTreeMap<String, BTreeMap<AnalysisLanguage, Entry>>;

/// One rule concept of the catalog.
#[derive(Debug)]
pub(super) struct Row {
    pub(super) name: String,
    pub(super) category: String,
    pub(super) presets: BTreeSet<RulePreset>,
    pub(super) statuses: BTreeMap<AnalysisLanguage, Status>,
    pub(super) reasons: BTreeMap<AnalysisLanguage, String>,
    pub(super) ids: BTreeMap<AnalysisLanguage, String>,
    pub(super) counterparts: BTreeMap<String, Vec<String>>,
    pub(super) page: String,
    /// The status of a row of the text scope (`scope = "text"`), which has no language.
    pub(super) text: Option<Status>,
    pub(super) cwe: Vec<String>,
    pub(super) sources: Vec<String>,
}

impl Row {
    pub(super) fn status(&self, language: AnalysisLanguage) -> &Status {
        self.statuses.get(&language).unwrap_or(&Status::NotApplicable)
    }

    pub(super) fn reason(&self, language: AnalysisLanguage) -> &str {
        self.reasons.get(&language).map_or(UNLISTED_REASON, String::as_str)
    }

    pub(super) fn id_for(&self, language: AnalysisLanguage) -> String {
        self.ids.get(&language).cloned().unwrap_or_else(|| format!("ward:{}/{}", key(language), self.name))
    }

    /// The id of the rule of a text row.
    pub(super) fn text_id(&self) -> String {
        format!("ward:secrets/{}", self.name)
    }

    /// The languages in which the row has `status`, in the order of the languages.
    pub(super) fn languages(&self, status: fn(&Status) -> bool) -> Vec<AnalysisLanguage> {
        all_languages().into_iter().filter(|language| status(self.status(*language))).collect()
    }

    /// The ids of the implemented rules of the row: one per language, or the text rule.
    pub(super) fn implemented_ids(&self) -> Vec<String> {
        let mut ids: Vec<String> = self.languages(|status| *status == Status::Implemented).into_iter().map(|language| self.id_for(language)).collect();
        if self.text == Some(Status::Implemented) {
            ids.push(self.text_id());
        }
        ids
    }

    /// A breaking-change rule of the OpenAPI diff compares two documents and has no definition.
    pub(super) fn breaking(&self) -> bool {
        self.counterparts.contains_key("oasdiff")
    }
}

pub(super) fn testdata() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testdata")
}

fn docs() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../website/src/content/docs")
}

pub(super) fn read(path: &Path) -> String {
    fs::read_to_string(path).unwrap_or_else(|error| panic!("{}: {error}", path.display()))
}

fn table(text: &str, source: &str) -> Table {
    text.parse::<Table>().unwrap_or_else(|error| panic!("catalog file '{source}' is not valid TOML: {error}"))
}

fn language(name: &str) -> Result<AnalysisLanguage, String> {
    ward_analysis_engine::domain::language::by_key(name).ok_or_else(|| format!("'{name}' is not an engine language"))
}

/// A concept name: lower-case words joined by hyphens.
fn is_name(text: &str) -> bool {
    text.split('-').all(|word| !word.is_empty() && word.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit()))
}

/// An issue reference: `#` and a number without a leading zero.
fn is_issue(text: &str) -> bool {
    text.strip_prefix('#').is_some_and(|number| !number.starts_with('0') && !number.is_empty() && number.chars().all(|c| c.is_ascii_digit()))
}

fn strings(value: Option<&Value>, what: &str) -> Result<Vec<String>, String> {
    let message = || format!("'{what}' must be a list of strings");
    value.map_or_else(
        || Ok(Vec::new()),
        |value| {
            value
                .as_array()
                .ok_or_else(message)?
                .iter()
                .map(|item| item.as_str().filter(|text| !text.trim().is_empty()).map(str::to_owned).ok_or_else(message))
                .collect()
        },
    )
}

/// The status and issue of a status-file value: `"implemented"` or `{ status, issue }`.
fn entry(value: &Value, source: &str, name: &str) -> Entry {
    let status = match value {
        Value::String(status) => Some((status.clone(), String::new())),
        Value::Table(entry) => entry
            .get("status")
            .and_then(Value::as_str)
            .map(|status| (status.to_owned(), entry.get("issue").and_then(Value::as_str).unwrap_or_default().to_owned())),
        _ => None,
    };
    status.unwrap_or_else(|| panic!("catalog status file '{source}', row '{name}' must be a status text or {{ status, issue }}"))
}

/// The status of a language: a planned row names its issue, a not-applicable row gives its reason.
fn language_status((status, issue): &Entry, reason: &str, what: &str) -> Result<Status, String> {
    let status = match status.as_str() {
        "implemented" => Status::Implemented,
        "planned" if is_issue(issue) => Status::Planned(issue.clone()),
        "planned" => return Err("a planned rule must name its issue as #<number>".to_owned()),
        "not-applicable" => Status::NotApplicable,
        _ => return Err(format!("unknown status for {what}")),
    };
    if !matches!(status, Status::Planned(_)) && !issue.is_empty() {
        return Err("only a planned rule names an issue".to_owned());
    }
    if status == Status::NotApplicable && reason.trim().is_empty() {
        return Err("a not-applicable rule must give a reason".to_owned());
    }
    if status != Status::NotApplicable && !reason.is_empty() {
        return Err("only a not-applicable rule gives a reason".to_owned());
    }
    Ok(status)
}

/// The status lines of one status file by row name; empty when the file is absent.
pub(super) fn status_file(path: &Path) -> BTreeMap<String, Entry> {
    if !path.is_file() {
        return BTreeMap::new();
    }
    let source = path.display().to_string();
    table(&read(path), &source).iter().map(|(name, value)| (name.clone(), entry(value, &source, name))).collect()
}

/// The statuses of the rows of catalog file `stem`, read from `catalog/status/<language>/<stem>.toml`.
pub(super) fn status_files(stem: &str) -> Statuses {
    let mut rows: Statuses = BTreeMap::new();
    for language in all_languages() {
        for (name, entry) in status_file(&testdata().join(format!("catalog/status/{}/{stem}.toml", key(language)))) {
            rows.entry(name).or_default().insert(language, entry);
        }
    }
    rows
}

/// The rows of one catalog file that has no status files.
pub(super) fn parse(source: &str, text: &str) -> Vec<Row> {
    parse_with(source, text, &BTreeMap::new(), &BTreeMap::new())
}

/// The rows of one catalog file, with the statuses its language and text status files give.
pub(super) fn parse_with(source: &str, text: &str, external: &Statuses, text_external: &BTreeMap<String, Entry>) -> Vec<Row> {
    let page = source.rsplit('/').next().unwrap_or(source).trim_end_matches(".toml").to_owned();
    let rules = table(text, source).remove("rule").map_or_else(Vec::new, |rules| rules.as_array().cloned().unwrap_or_default());
    let rows: Vec<Row> = rules
        .iter()
        .map(|rule| {
            let rule = rule.as_table().unwrap_or_else(|| panic!("catalog file '{source}': a rule must be a table"));
            row(rule, &page, external, text_external).unwrap_or_else(|message| {
                let name = rule.get("name").and_then(Value::as_str).unwrap_or_default();
                panic!("catalog file '{source}', rule '{name}' cannot be used: {message}")
            })
        })
        .collect();
    for name in external.keys().chain(text_external.keys()) {
        assert!(rows.iter().any(|row| row.name == *name), "catalog file '{source}' has no row '{name}' but a status file names it");
    }
    rows
}

fn row(rule: &Table, page: &str, external: &Statuses, text_external: &BTreeMap<String, Entry>) -> Result<Row, String> {
    let name = rule.get("name").and_then(Value::as_str).filter(|name| !name.trim().is_empty()).ok_or("'name' must be a non-blank string")?.to_owned();
    if !is_name(&name) {
        return Err(format!("rule name '{name}' must be lower-case words"));
    }
    let empty = Table::new();
    let sub = |field: &str| rule.get(field).and_then(Value::as_table).unwrap_or(&empty);
    let (status, issues, reasons) = (sub("status"), sub("issues"), sub("not-applicable"));
    let mut entries: BTreeMap<AnalysisLanguage, Entry> = BTreeMap::new();
    for (lang, value) in status {
        let issue = issues.get(lang).and_then(Value::as_str).unwrap_or_default();
        entries.insert(language(lang)?, (value.as_str().unwrap_or_default().to_owned(), issue.to_owned()));
    }
    for (lang, entry) in external.get(&name).into_iter().flatten() {
        if entries.insert(*lang, entry.clone()).is_some() {
            return Err(format!("the status of {} is in the row and in a status file", key(*lang)));
        }
    }
    let mut statuses = BTreeMap::new();
    let mut given = BTreeMap::new();
    for (lang, entry) in &entries {
        let reason = reasons.get(key(*lang)).and_then(Value::as_str).unwrap_or_default();
        statuses.insert(*lang, language_status(entry, reason, key(*lang))?);
        if !reason.is_empty() {
            given.insert(*lang, reason.to_owned());
        }
    }
    if let Some(lang) = issues.keys().find(|lang| !status.contains_key(*lang)) {
        return Err(format!("'issues' names {lang} with no status"));
    }
    for lang in reasons.keys() {
        if !entries.contains_key(&language(lang)?) {
            return Err(format!("'not-applicable' names {lang} with no status"));
        }
    }
    let mut ids = BTreeMap::new();
    for (lang, id) in sub("ids") {
        let language = language(lang)?;
        let id = id.as_str().filter(|id| !id.trim().is_empty()).ok_or_else(|| format!("'ids.{lang}' must be a non-blank string"))?;
        let prefix = format!("ward:{}/", key(language));
        if !id.strip_prefix(&prefix).is_some_and(is_name) {
            return Err(format!("rule '{name}' has id '{id}', which must be {prefix}<name>"));
        }
        ids.insert(language, id.to_owned());
    }
    let mut counterparts = BTreeMap::new();
    for (field, value) in rule {
        if TOOLS.iter().any(|(tool, _)| tool == field) {
            counterparts.insert(field.clone(), strings(Some(value), field)?);
        } else if !RESERVED.contains(&field.as_str()) {
            return Err(format!("unknown key '{field}'"));
        }
    }
    let presets = strings(rule.get("presets"), "presets")?
        .iter()
        .map(|preset| RulePreset::by_key(preset).filter(|preset| *preset != RulePreset::None).ok_or_else(|| format!("'presets' value '{preset}' is not standard or strict")))
        .collect::<Result<_, _>>()?;
    let text = match rule.get("scope") {
        None => None,
        Some(scope) => {
            let entry = text_external.get(&name).filter(|_| scope.as_str() == Some("text")).ok_or("'scope' must be \"text\" and the row needs a status")?;
            Some(language_status(entry, "", "text")?)
        }
    };
    Ok(Row {
        category: rule.get("category").and_then(Value::as_str).unwrap_or_default().to_owned(),
        presets,
        statuses,
        reasons: given,
        ids,
        counterparts,
        page: page.to_owned(),
        text,
        cwe: strings(rule.get("cwe"), "cwe")?,
        sources: strings(rule.get("sources"), "sources")?,
        name,
    })
}

/// Fails when two rows share a name or name the same upstream rule: a rule is mapped exactly once.
pub(super) fn check_unique(rows: &[Row]) {
    let mut owners: BTreeMap<String, String> = BTreeMap::new();
    for row in rows {
        let owner = format!("{} ({})", row.name, row.page);
        let mut claims = vec![(format!("name/{}", row.name), format!("Rule name '{}'", row.name))];
        for (tool, rules) in &row.counterparts {
            claims.extend(rules.iter().map(|rule| (format!("{tool}/{rule}"), format!("The {tool} rule '{rule}'"))));
        }
        for (claim, subject) in claims {
            if let Some(previous) = owners.insert(claim, owner.clone()) {
                panic!("{subject} is in the catalog twice: in row {previous} and in row {owner}. Keep one row per rule.");
            }
        }
    }
}

/// Every row of the catalog files that `catalog/files.txt` lists, in that order.
pub(super) fn catalog() -> Vec<Row> {
    let rows: Vec<Row> = read(&testdata().join("catalog/files.txt"))
        .lines()
        .filter(|line| !line.trim().is_empty())
        .flat_map(|stem| {
            let source = format!("catalog/{stem}.toml");
            let text = status_file(&testdata().join(format!("catalog/status/text/{stem}.toml")));
            parse_with(&source, &read(&testdata().join(&source)), &status_files(stem), &text)
        })
        .collect();
    check_unique(&rows);
    rows
}

/// The bundled rules and the documentation examples, which catalog rows may also describe.
pub(super) fn definitions() -> Vec<RuleDefinition> {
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

/// The ids of the bundled rules that a check after an edit leaves to the full check, as the engine says.
fn waiting_rules() -> BTreeSet<String> {
    let toolkit = bundled_toolkit();
    toolkit.engine.waiting_rules(&toolkit.catalog)
}

/// The section of the index page that lists [`waiting_rules`], one line per language.
fn waiting_section() -> Vec<String> {
    let mut by_language: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for id in waiting_rules() {
        let language = id.split_once('/').map_or(id.as_str(), |(prefix, _)| prefix.trim_start_matches("ward:")).to_owned();
        by_language.entry(language).or_default().push(format!("`{id}`"));
    }
    let mut lines: Vec<String> = [
        "",
        "## Rules that wait for the full check",
        "",
        "A [check after an edit](/commands/check/#partial-checks) that analyses only the edited files does not run",
        "these rules, because they need the whole project. A full check runs them. The architecture rules that",
        "`ward.toml` and `ward-architecture.toml` declare wait too.",
        "",
    ]
    .map(str::to_owned)
    .into();
    lines.extend(by_language.iter().map(|(language, ids)| format!("- {language}: {}", ids.join(", "))));
    lines
}

/// The ids of the bundled rules that propose a newer API or syntax and so read the project's targets.
fn reading_targets() -> BTreeSet<String> {
    let newer = |rule: &&RuleDefinition| RuleBody::parse(rule.body()).is_ok_and(|mut body| body.take_string("check").as_deref() == Some("csharp-newer-form"));
    bundled_toolkit().catalog.iter().filter(newer).map(|rule| format!("`{}`", rule.id())).collect()
}

/// The section of the index page that lists [`reading_targets`].
fn targets_section() -> Vec<String> {
    let mut lines: Vec<String> = [
        "",
        "## Rules that read the project's targets",
        "",
        "These rules propose an API or a syntax that not every project has. They read the target frameworks and the",
        "language version of the project and report only where every target that compiles the line has it; see",
        "[target versions](/configuration/ward-rules/).",
        "",
    ]
    .map(str::to_owned)
    .into();
    lines.extend(reading_targets().into_iter().map(|id| format!("- {id}")));
    lines
}

/// The ids of the rules of `rules` that follow data into other files: those of capability `TAINT`, by language.
fn reading_other_files(rules: &[RuleDefinition]) -> BTreeMap<String, BTreeSet<String>> {
    let mut by_language: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for rule in rules.iter().filter(|rule| rule.capability() == RuleCapability::Taint) {
        for language in rule.languages() {
            by_language.entry(key(*language).to_owned()).or_default().insert(format!("`{}`", rule.id()));
        }
    }
    by_language
}

/// The section of the index page that lists [`reading_other_files`], one line per language.
fn other_files_section() -> Vec<String> {
    let mut lines: Vec<String> = [
        "",
        "## Rules that follow data into other files",
        "",
        "These rules read the files that a file depends on, so an edit of one file can change their findings in",
        "another. [Security rules](/reference/security-rules/) describes how far each language follows a value.",
        "",
    ]
    .map(str::to_owned)
    .into();
    let by_language = reading_other_files(&bundled_toolkit().catalog);
    lines.extend(by_language.into_iter().map(|(language, ids)| format!("- {language}: {}", ids.into_iter().collect::<Vec<_>>().join(", "))));
    lines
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
    lines.extend(waiting_section());
    lines.extend(targets_section());
    lines.extend(other_files_section());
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
pub(super) fn pages(rows: &[Row], definitions: &[RuleDefinition]) -> Vec<(String, String)> {
    let mut names: Vec<String> = Vec::new();
    let mut by_page: BTreeMap<&str, Vec<&Row>> = BTreeMap::new();
    for row in rows.iter().filter(|row| row.text.is_none()) {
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
    rows.extend(parse("catalog/checkstyle-sizes.toml", added));
    let after = pages(&rows, &definitions);
    let sizes = after.iter().find(|(path, _)| path == "reference/rules/checkstyle-sizes.mdx").expect("page");
    assert!(sizes.1.contains("| `brand-new-rule` | sizes | [#284](https://github.com/RicardoRB/ward-ai/issues/284) |"));
    assert_ne!(before, after);
}

#[test]
fn the_index_lists_the_rules_that_read_the_project_targets() {
    let section = targets_section().join("\n");
    for rule in ["utf8-string-literal", "file-scoped-namespace", "index-from-end", "zero-length-array-allocation", "out-of-range-guard-throw-helper", "enum-generic-overload"] {
        assert!(section.contains(&format!("`ward:csharp/{rule}`")), "{section}");
    }
    assert_eq!(reading_targets().len(), 6);
}

#[test]
fn the_index_lists_the_rules_that_wait_for_the_full_check_and_no_rule_of_one_file() {
    let section = waiting_section().join("\n");
    for waits in ["ward:java/duplicate-code", "ward:python/unused-function", "ward:java/np-unwritten-public-or-protected-field"] {
        assert!(section.contains(&format!("`{waits}`")), "{waits}: {section}");
    }
    assert!(!section.contains("`ward:python/print-empty-string`") && !section.contains("`ward:python/sql-injection`"), "{section}");
    assert!(index(&[]).contains(&section));
}

#[test]
fn the_index_lists_the_taint_rules_that_read_other_files_and_no_rule_of_one_file() {
    let section = other_files_section().join("\n");
    for reads in ["ward:swift/command-injection", "ward:rust/sql-injection", "ward:java/command-injection", "ward:python/sql-injection"] {
        assert!(section.contains(&format!("`{reads}`")), "{reads}: {section}");
    }
    assert!(!section.contains("`ward:python/print-empty-string`") && !section.contains("`ward:rust/unsafe-public-function`"), "{section}");
    assert!(index(&[]).contains(&section));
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
