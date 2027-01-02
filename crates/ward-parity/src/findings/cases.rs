//! The fixture cases of the rules that have no finding on either side after the passes over the tree.
//! Each case is a project of its own, with the options, file names and project files its rule folder
//! gives, and both binaries check it. What still reports nothing is sorted by why.

use super::judge::Outcome;
use super::passes::{self, NOT_COMPARED, Pass};
use super::side::{Failure, Results, Side};
use super::tree;
use crate::run::{copy_tree, parallel};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::thread;

/// What sets the findings of a fixture case apart from those of the tree.
const LABEL: &str = "fixture case";
/// Keeps the caches of the cases apart from those of the passes over the tree.
const FIRST_CACHE: usize = 1000;
const SWIFT_MANIFEST: &str = "// swift-tools-version:6.0\nimport PackageDescription\nlet package = Package(name: \"Fixture\")\n";

/// The rules that report nothing on either side, by why.
pub type Silent = BTreeMap<String, Vec<String>>;

/// One fixture file of one rule.
struct Case {
    rule: String,
    /// `violating`, `passing-small`, ...
    stem: String,
    file: PathBuf,
    /// The `[target-version]` of the case, when it sets one.
    version: Option<&'static str>,
}

/// The rounds of target versions the cases are checked at: first with none; then, for the rules
/// still quiet in a language with rules that apply from or up to a version, with the versions at
/// which each of those rules applies in one run at least.
fn rounds(shard: &str) -> &'static [&'static [Option<&'static str>]] {
    match shard {
        "python" => &[&[None], &[Some("3.9"), Some("3.13")]],
        "java" => &[&[None], &[Some("25")]],
        _ => &[&[None]],
    }
}

impl Case {
    /// The folder of the case in the names of its findings.
    fn place(&self) -> String {
        self.version.map_or_else(|| self.stem.clone(), |version| format!("{}@{version}", self.stem))
    }
}

/// What the two binaries made of one case.
struct Checked {
    base: Result<Results, Failure>,
    head: Result<Results, Failure>,
}

/// The folder of a rule, `testdata/rules/<shard>/<name>`.
fn folder(tree: &Path, shard: &str, rule: &str) -> PathBuf {
    let name = rule.rsplit('/').next().unwrap_or_default();
    tree.join("testdata/rules").join(shard).join(name)
}

fn sorted(directory: &Path) -> Vec<PathBuf> {
    let mut found: Vec<PathBuf> = fs::read_dir(directory)
        .map(|entries| entries.filter_map(|e| e.ok().map(|e| e.path())).collect())
        .unwrap_or_default();
    found.sort();
    found
}

fn name(path: &Path) -> &str {
    path.file_name().and_then(|n| n.to_str()).unwrap_or_default()
}

/// A `violating` or `passing` file of a rule folder. A secret rule also reads `.txt` files.
fn is_case(shard: &str, path: &Path) -> bool {
    let file = name(path);
    let text = shard != "secrets" && file.ends_with(".txt");
    let case = file.starts_with("violating.") || file.starts_with("violating-");
    let passing = file.starts_with("passing.") || file.starts_with("passing-");
    (case || passing) && path.is_file() && !text && !file.ends_with(".toml")
}

fn cases_of(tree: &Path, shard: &str, rules: &BTreeSet<&String>, versions: &[Option<&'static str>]) -> Vec<Case> {
    let mut cases = Vec::new();
    for rule in rules {
        let files = sorted(&folder(tree, shard, rule));
        for file in files.into_iter().filter(|path| is_case(shard, path)) {
            let stem = file.file_stem().and_then(|n| n.to_str()).unwrap_or_default().to_owned();
            for &version in versions {
                cases.push(Case { rule: (*rule).clone(), stem: stem.clone(), file: file.clone(), version });
            }
        }
    }
    cases
}

/// The `-case` of `violating-case`, or nothing.
fn suffix(stem: &str) -> &str {
    stem.find('-').map_or("", |at| &stem[at..])
}

/// The settings a C# fixture is built with: its `project.txt`, or the framework its name or a
/// marker file gives.
fn csharp_settings(rule: &Path, stem: &str) -> Option<String> {
    let listed = [format!("project{}.txt", suffix(stem)), "project.txt".to_owned()];
    if let Some(text) = listed.iter().find_map(|file| fs::read_to_string(rule.join(file)).ok()) {
        return Some(text);
    }
    let named = ["net6", "net7", "net8", "net10", "net48"].into_iter().find(|net| stem.ends_with(&format!("-{net}")));
    let marked = ["net10", "net8"].into_iter().find(|net| rule.join(format!("{net}.txt")).is_file());
    named.or(marked).map(|net| match net {
        "net48" => "target=net48".to_owned(),
        net => format!("target={net}.0"),
    })
}

fn setting<'a>(settings: &'a str, key: &str) -> Option<&'a str> {
    let mut lines = settings.lines().filter_map(|line| line.split_once('='));
    lines.find(|(found, _)| found.trim() == key).map(|(_, value)| value.trim())
}

/// The project file that says what `settings` says.
fn csproj(settings: &str, executable: bool) -> String {
    let keys = [("target", "TargetFramework"), ("lang", "LangVersion"), ("nullable", "Nullable"), ("root", "RootNamespace"), ("neutral", "NeutralLanguage")];
    let mut properties = "<ImplicitUsings>enable</ImplicitUsings>".to_owned();
    for (key, element) in keys {
        if let Some(value) = setting(settings, key) {
            let element = if value.contains(',') { "TargetFrameworks" } else { element };
            let value = value.replace(',', ";");
            properties.push_str(&format!("<{element}>{value}</{element}>"));
        }
    }
    if executable {
        properties.push_str("<OutputType>Exe</OutputType>");
    }
    format!("<Project Sdk=\"Microsoft.NET.Sdk\"><PropertyGroup>{properties}</PropertyGroup></Project>\n")
}

/// The project files of the rule folder: its `project/` and the `violating_*` companions.
fn companions(rule: &Path, stem: &str, to: &Path) -> io::Result<()> {
    let own = stem.starts_with("passing") && rule.join("passing-project").is_dir();
    let project = rule.join(if own { "passing-project" } else { "project" });
    if project.is_dir() {
        copy_tree(&project, to, &[])?;
    }
    for file in sorted(rule).iter().filter(|path| name(path).starts_with("violating_")) {
        fs::copy(file, to.join(name(file)))?;
    }
    Ok(())
}

/// A package whose library is the fixture file, which the Rust type facts are read from; the
/// manifest of the rule folder's `project/` stands.
fn cargo_manifest(to: &Path, unit: &Path, package: &str) -> io::Result<()> {
    let manifest = to.join("Cargo.toml");
    if manifest.exists() {
        return Ok(());
    }
    let path = super::passes::quoted(&unit.to_string_lossy());
    let head = format!("[package]\nname = \"{package}\"\nversion = \"0.1.0\"\nedition = \"2024\"\n");
    fs::write(manifest, format!("{head}[lib]\npath = {path}\n"))
}

/// Lays the project of a case out in `to`, and gives the path of the fixture file in it.
fn lay_out(shard: &str, case: &Case, to: &Path) -> io::Result<PathBuf> {
    fs::create_dir_all(to)?;
    let rule = case.file.parent().unwrap_or(&case.file);
    companions(rule, &case.stem, to)?;
    let listed = tree::wanted(rule, &case.file, shard == "android");
    let mut unit = listed.unwrap_or_else(|| match shard {
        "openapi" => PathBuf::from("openapi.yaml"),
        _ => PathBuf::from(name(&case.file)),
    });
    if shard == "csharp"
        && let Some(settings) = csharp_settings(rule, &case.stem)
    {
        fs::write(to.join("Fixture.csproj"), csproj(&settings, rule.join("exe.txt").is_file()))?;
        unit = setting(&settings, "folder").map_or(unit.clone(), |folder| Path::new(folder).join(&unit));
    }
    if shard == "rust" {
        cargo_manifest(to, &unit, "fixture")?;
    }
    if shard == "swift" {
        fs::write(to.join("Package.swift"), SWIFT_MANIFEST)?;
    }
    let file = to.join(&unit);
    if let Some(parent) = file.parent() {
        fs::create_dir_all(parent)?;
    }
    fs::copy(&case.file, file)?;
    Ok(unit)
}

/// The check of the one rule of a case, with the options of its folder.
fn pass(shard: &str, case: &Case, directory: &Path, unit: &Path) -> Pass {
    let rule = case.file.parent().unwrap_or(&case.file);
    let file = rule.join(format!("options{}.toml", suffix(&case.stem)));
    let options = fs::read_to_string(file).unwrap_or_default();
    let mut pass = passes::optioned(directory, &[(case.rule.clone(), options)]);
    match shard {
        "secrets" => pass = passes::one_gate(directory, "secrets", "secrets", ""),
        "openapi" => {
            let spec = format!("spec = {}\n", passes::quoted(&unit.to_string_lossy()));
            let selection = pass.files.pop();
            pass = passes::one_gate(directory, "lint", "openapi-lint", &spec);
            pass.files.extend(selection);
        }
        _ => {}
    }
    if let Some(version) = case.version
        && let Some((_, selection)) = pass.files.iter_mut().find(|(file, _)| *file == "ward-rules.toml")
    {
        selection.push_str(&format!("\n[target-version]\n{shard} = \"{version}\"\n"));
    }
    pass.label = LABEL;
    pass.optioned = Vec::new();
    pass.prefix = format!("testdata/rules/{shard}/{}/{}/", name(rule), case.place());
    pass
}

fn check(side: &Side, shard: &str, case: &Case, number: usize) -> Result<Results, Failure> {
    let directory = side.work.join("cases").join(number.to_string());
    let unit = lay_out(shard, case, &directory)
        .map_err(|e| Failure::Broken(format!("{}: {e}", case.file.display())))?;
    let mut results = side.try_pass(&pass(shard, case, &directory, &unit), FIRST_CACHE + number)?;
    results.findings.retain(|rule, _| *rule == case.rule);
    // Removed at once: hundreds of cases and their caches need not stay on disk.
    for used in [directory, side.work.join(format!("cache-{}", FIRST_CACHE + number))] {
        if used.is_dir() {
            fs::remove_dir_all(&used).map_err(|e| Failure::Broken(format!("{}: {e}", used.display())))?;
        }
    }
    Ok(results)
}

fn merge(into: &mut Results, from: Results) {
    for (rule, findings) in from.findings {
        let known = into.findings.entry(rule).or_default();
        for (finding, times) in findings {
            *known.entry(finding).or_insert(0) += times;
        }
    }
    into.errors.extend(from.errors);
    into.skipped.extend(from.skipped);
    into.analysed += from.analysed;
}

fn reports(outcome: &Outcome, rule: &str) -> bool {
    outcome.base.findings.contains_key(rule) || outcome.head.findings.contains_key(rule)
}

/// Takes one case into the outcome; a case neither binary can run is noted in `unrunnable`.
fn take(
    outcome: &mut Outcome,
    unrunnable: &mut BTreeMap<String, String>,
    rule: &str,
    checked: Checked,
) -> Result<(), String> {
    match (checked.base, checked.head) {
        (Ok(base), Ok(head)) => {
            merge(&mut outcome.base, base);
            merge(&mut outcome.head, head);
        }
        (Err(_), Err(head)) => {
            unrunnable.insert(rule.to_owned(), head.message().to_owned());
        }
        (Err(Failure::Refused(_)), Ok(_)) => outcome.refused.push(rule.to_owned()),
        (Err(failure), Ok(_)) => {
            return Err(format!("the base binary cannot run the fixture case of {rule}: {}", failure.message()));
        }
        (Ok(_), Err(failure)) => {
            return Err(format!("the head binary cannot run the fixture case of {rule}: {}", failure.message()));
        }
    }
    Ok(())
}

/// A Rust case with no options and no project of its own: it is one crate of the shared workspace,
/// which loads the standard library once for all of them.
fn batches(shard: &str, case: &Case) -> bool {
    let rule = case.file.parent().unwrap_or(&case.file);
    let options = rule.join(format!("options{}.toml", suffix(&case.stem)));
    shard == "rust" && !options.is_file() && !rule.join("project").is_dir()
}

/// Lays the cases out as the members of one workspace in `to`, and gives their rules.
fn workspace(cases: &[&Case], to: &Path) -> io::Result<BTreeSet<String>> {
    let mut members = Vec::new();
    for (number, case) in cases.iter().enumerate() {
        let member = format!("c{number}");
        let directory = to.join(&member);
        let unit = lay_out("batch", case, &directory)?;
        cargo_manifest(&directory, &unit, &format!("fixture-{number}"))?;
        members.push(super::passes::quoted(&member));
    }
    let manifest = format!("[workspace]\nresolver = \"3\"\nmembers = [{}]\n", members.join(", "));
    fs::write(to.join("Cargo.toml"), manifest)?;
    Ok(cases.iter().map(|case| case.rule.clone()).collect())
}

/// The findings of each member's own rule, named after its case.
fn of_members(shard: &str, cases: &[&Case], results: Results) -> Results {
    let mut kept = Results { errors: results.errors, skipped: results.skipped, analysed: results.analysed, ..Results::default() };
    for (rule, findings) in results.findings {
        for (mut finding, times) in findings {
            let Some((member, unit)) = finding.file.split_once('/') else { continue };
            let number = member.strip_prefix('c').and_then(|n| n.parse::<usize>().ok());
            let Some(case) = number.and_then(|n| cases.get(n)).filter(|case| case.rule == rule) else { continue };
            let folder = name(case.file.parent().unwrap_or(&case.file));
            finding.file = format!("testdata/rules/{shard}/{folder}/{}/{unit}", case.place());
            finding.label = LABEL.to_owned();
            *kept.findings.entry(rule.clone()).or_default().entry(finding).or_insert(0) += times;
        }
    }
    kept
}

/// One check of all the batched cases, with every one of their rules.
fn check_batch(side: &Side, shard: &str, cases: &[&Case]) -> Result<Results, Failure> {
    let directory = side.work.join("batch");
    let rules = workspace(cases, &directory).map_err(|e| Failure::Broken(format!("the workspace of the cases: {e}")))?;
    let listed: Vec<String> = rules.iter().map(|id| passes::quoted(id)).collect();
    let extra = format!("honor-suppressions = false\nrules = [{}]\n", listed.join(", "));
    let mut pass = passes::one_gate(&directory, "ward", "ward", &extra);
    pass.counts = vec![rules.len()];
    Ok(of_members(shard, cases, side.try_pass(&pass, FIRST_CACHE - 1)?))
}

/// Runs the batched cases of both binaries and adds what they report.
fn cover_batch(shard: &str, base: &Side, head: &Side, cases: &[&Case], outcome: &mut Outcome) -> Result<(), String> {
    if cases.is_empty() {
        return Ok(());
    }
    let (of_base, of_head) = thread::scope(|scope| {
        let of_base = scope.spawn(|| check_batch(base, shard, cases));
        let of_head = check_batch(head, shard, cases);
        let of_base = of_base.join().unwrap_or_else(|_| Err(Failure::Broken("the base run panicked".to_owned())));
        (of_base, of_head)
    });
    let failed = |side: &str, failure: Failure| format!("the {side} binary cannot run the Rust fixture cases: {}", failure.message());
    merge(&mut outcome.base, of_base.map_err(|failure| failed("base", failure))?);
    merge(&mut outcome.head, of_head.map_err(|failure| failed("head", failure))?);
    Ok(())
}

/// Runs one round of the cases of the rules still quiet, and notes those neither binary can run.
fn cover_round(
    shard: &str,
    sides: (&Side, &Side),
    versions: &[Option<&'static str>],
    outcome: &mut Outcome,
    unrunnable: &mut BTreeMap<String, String>,
) -> Result<(), String> {
    let (base, head) = sides;
    let both: BTreeSet<&String> = base.rules.intersection(head.rules).collect();
    let quiet: BTreeSet<&String> = both.into_iter().filter(|rule| !reports(outcome, rule)).collect();
    let cases = if shard == "build" { Vec::new() } else { cases_of(head.tree, shard, &quiet, versions) };
    let (batched, alone): (Vec<&Case>, Vec<&Case>) = cases.iter().partition(|case| batches(shard, case));
    cover_batch(shard, base, head, &batched, outcome)?;
    let numbered: Vec<(usize, &Case)> = alone.iter().copied().enumerate().collect();
    let jobs = thread::available_parallelism().map_or(2, usize::from);
    let checked = parallel(&numbered, jobs, |(number, case)| Checked {
        base: check(base, shard, case, *number),
        head: check(head, shard, case, *number),
    });
    for (case, checked) in alone.iter().zip(checked) {
        take(outcome, unrunnable, &case.rule, checked)?;
    }
    Ok(())
}

/// Runs the fixture cases of the rules both binaries have and neither reports on the tree, adds
/// what they report to the outcome, and sorts what still reports nothing.
pub fn cover(shard: &str, base: &Side, head: &Side, outcome: &mut Outcome) -> Result<(), String> {
    let mut unrunnable = BTreeMap::new();
    for versions in rounds(shard) {
        cover_round(shard, (base, head), versions, outcome, &mut unrunnable)?;
    }
    let still: Vec<&String> = base.rules.union(head.rules).filter(|rule| !reports(outcome, rule)).collect();
    for rule in still {
        let both = base.rules.contains(rule) && head.rules.contains(rule);
        let why = why(head.tree, shard, rule, both, unrunnable.get(rule));
        outcome.silent.entry(why).or_default().push(rule.clone());
    }
    Ok(())
}

/// Whether some `expected*.txt` of the folder lists a finding.
fn expects_findings(rule: &Path) -> bool {
    sorted(rule).iter().any(|path| {
        let file = name(path);
        let listed = file.starts_with("expected") && file.ends_with(".txt");
        let positions = !file.starts_with("expected-messages") && !file.starts_with("expected-unknown");
        listed && positions && fs::read_to_string(path).is_ok_and(|text| !text.trim().is_empty())
    })
}

/// Why `rule` reports nothing.
fn why(tree: &Path, shard: &str, rule: &str, both: bool, failed: Option<&String>) -> String {
    let folder = folder(tree, shard, rule);
    if !both {
        "only one binary has them".to_owned()
    } else if NOT_COMPARED.contains(&rule) {
        "not run: they need a build tool".to_owned()
    } else if shard == "build" {
        "no build policy fixture makes them report".to_owned()
    } else if !folder.is_dir() {
        format!("no fixture folder below testdata/rules/{shard}/")
    } else if !expects_findings(&folder) {
        "their fixtures expect no finding".to_owned()
    } else if let Some(error) = failed {
        format!("their fixture case cannot be run by either binary: {error}")
    } else if folder.join("types.json").is_file() {
        "their fixtures give type facts (types.json), which the command line cannot receive".to_owned()
    } else {
        "their fixtures expect findings that neither binary reports from the command line".to_owned()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::findings::side::Finding;
    use crate::run::Scratch;

    fn case(root: &Path, shard: &str, rule: &str, file: &str, beside: &[(&str, &str)]) -> Case {
        let folder = root.join("testdata/rules").join(shard).join(rule);
        fs::create_dir_all(&folder).unwrap();
        for (name, text) in beside.iter().chain(&[(file, "code")]) {
            fs::write(folder.join(name), text).unwrap();
        }
        let stem = file.split('.').next().unwrap().to_owned();
        Case { rule: format!("ward:{shard}/{rule}"), stem, file: folder.join(file), version: None }
    }

    #[test]
    fn a_case_is_laid_out_with_the_project_files_its_rule_folder_asks_for() {
        let scratch = Scratch::new("cases").unwrap();
        let root = scratch.path();
        let csharp = case(root, "csharp", "a", "violating.cs", &[("project.txt", "target=net8.0,net9.0\nfolder=Models\n")]);
        let to = root.join("csharp");
        assert_eq!(lay_out("csharp", &csharp, &to).unwrap(), Path::new("Models").join("violating.cs"));
        let project = fs::read_to_string(to.join("Fixture.csproj")).unwrap();
        assert!(project.contains("<TargetFrameworks>net8.0;net9.0</TargetFrameworks>"), "{project}");
        let rust = case(root, "rust", "b", "violating.rs", &[("filename-violating.txt", "src/lib.rs")]);
        let to = root.join("rust");
        lay_out("rust", &rust, &to).unwrap();
        assert!(to.join("src/lib.rs").is_file());
        assert!(fs::read_to_string(to.join("Cargo.toml")).unwrap().contains("[lib]\npath = \"src/lib.rs\""));
        let python = case(root, "python", "c", "violating.py", &[("path-violating.txt", "re.py")]);
        assert_eq!(lay_out("python", &python, &root.join("python")).unwrap(), Path::new("re.py"));
    }

    #[test]
    fn a_batched_crate_gives_the_findings_of_its_own_rule_under_the_name_of_its_case() {
        let scratch = Scratch::new("batch").unwrap();
        let root = scratch.path();
        let one = case(root, "rust", "one", "violating.rs", &[]);
        let two = case(root, "rust", "two", "violating.rs", &[]);
        let to = root.join("work");
        assert_eq!(workspace(&[&one, &two], &to).unwrap().len(), 2);
        assert!(fs::read_to_string(to.join("Cargo.toml")).unwrap().contains("members = [\"c0\", \"c1\"]"));
        let finding = |file: &str| Finding { file: file.to_owned(), line: 1, column: 1, certainty: "high".to_owned(), severity: "error".to_owned(), label: String::new() };
        let mut results = Results::default();
        results.findings.insert(one.rule.clone(), BTreeMap::from([(finding("c0/violating.rs"), 1), (finding("c1/violating.rs"), 1)]));
        let kept = of_members("rust", &[&one, &two], results);
        let files: Vec<&str> = kept.findings[&one.rule].keys().map(|f| f.file.as_str()).collect();
        assert_eq!(files, ["testdata/rules/rust/one/violating/violating.rs"]);
    }
}
