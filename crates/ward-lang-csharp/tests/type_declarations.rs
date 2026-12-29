//! #1406: what each C# file declares is kept in the cache of a run. A run that reads the kept
//! entries gives the digest and the facts that a run without a cache gives, and parses only the
//! files that changed.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard};
use ward_analysis_api::domain::ir::{AnalysisLanguage, SourceUnit, Span, SyntaxNode};
use ward_analysis_api::domain::port::{AnalysisCache, LanguageFrontend, ParseResult, ProjectContext, TypeFacts, WorkLimit};
use ward_analysis_api::domain::types::{FactKind, ProjectProperties, UnitTypeFacts};
use ward_frontend::infrastructure::csharp::CSharpFrontend;
use ward_lang_csharp::application::type_declarations::StoredDeclarations;
use ward_lang_csharp::domain::types::{CSharpTypeFacts, DeclarationEntries, ProjectFlag, ProjectFlags, ProjectSettings};

#[derive(Default)]
struct MemoryCache(Mutex<BTreeMap<String, String>>);

impl MemoryCache {
    fn held(&self) -> MutexGuard<'_, BTreeMap<String, String>> {
        self.0.lock().expect("cache")
    }

    fn entries(&self) -> BTreeMap<String, String> {
        self.held().clone()
    }
}

impl AnalysisCache for MemoryCache {
    fn read(&self, key: &str) -> Option<String> {
        self.held().get(key).cloned()
    }

    fn write(&self, key: &str, value: &str) {
        self.held().insert(key.to_owned(), value.to_owned());
    }
}

/// The C# frontend, keeping the path of each file it parses.
#[derive(Default)]
struct Recording(Mutex<Vec<String>>);

impl Recording {
    /// The paths parsed, sorted, a path once for each parse of it.
    fn parsed(&self) -> Vec<String> {
        let mut paths = self.0.lock().expect("parses").clone();
        paths.sort();
        paths
    }
}

impl LanguageFrontend for Recording {
    fn parse(&self, unit: &SourceUnit) -> ParseResult {
        self.0.lock().expect("parses").push(unit.path().to_owned());
        CSharpFrontend.parse(unit)
    }
}

/// The paths a run is expected to parse, each once.
fn once(paths: &[&str]) -> Vec<String> {
    let mut sorted: Vec<String> = paths.iter().map(|path| (*path).to_owned()).collect();
    sorted.sort();
    sorted
}

/// A file that compares a `Price` with `null`.
const GUARD: &str = "public class Guard { bool Missing(Price price) => price == null; }\n";

/// What the facts know of one file.
type FileFacts = (Arc<UnitTypeFacts>, Option<ProjectProperties>);

/// What the facts know of a project.
#[derive(Debug, PartialEq)]
struct Known {
    digest: String,
    files: BTreeMap<String, FileFacts>,
}

fn spans(node: &SyntaxNode, found: &mut Vec<Span>) {
    found.push(node.span);
    node.children.iter().for_each(|child| spans(child, found));
}

/// Every fact of every node of `unit`.
fn facts_of(facts: &dyn TypeFacts, unit: &SourceUnit) -> FileFacts {
    let mut all = Vec::new();
    spans(&CSharpFrontend.parse(unit).tree, &mut all);
    let kinds = BTreeSet::from([FactKind::Type, FactKind::Shape, FactKind::Members, FactKind::Call, FactKind::Constant]);
    (facts.facts_of(unit, &all, &kinds), facts.project_properties(unit))
}

/// What a run knows of `units` with `settings`, and how often it parsed each file to index them.
fn analyse(units: &[SourceUnit], settings: &[ProjectSettings], cache: Option<&Arc<MemoryCache>>, release: &str) -> (Known, Vec<String>) {
    let frontend = Arc::new(Recording::default());
    let limit = Arc::new(WorkLimit::new(2).expect("threads"));
    let mut project = ProjectContext::new(units.to_vec(), BTreeMap::new(), Arc::clone(&frontend) as Arc<dyn LanguageFrontend>, limit);
    if let Some(cache) = cache {
        project = project.with_cache(Arc::clone(cache) as Arc<dyn AnalysisCache>);
    }
    let facts = CSharpTypeFacts::with_settings(settings.to_vec()).with_declaration_entries(Arc::new(StoredDeclarations::new(release)));
    let known = facts.for_project(&project).expect("facts");
    let parses = frontend.parsed();
    let files = units.iter().map(|unit| (unit.path().to_owned(), facts_of(known.as_ref(), unit))).collect();
    (Known { digest: known.project_digest(), files }, parses)
}

fn unit(path: &str, text: &str) -> SourceUnit {
    SourceUnit::new(path, AnalysisLanguage::CSharp, text).expect("unit")
}

/// A project that is analysed again after edits, with the entries of the runs before.
struct Project {
    units: Vec<SourceUnit>,
    settings: Vec<ProjectSettings>,
    cache: Arc<MemoryCache>,
}

impl Project {
    fn new(files: &[(&str, &str)]) -> Self {
        Self { units: files.iter().map(|(path, text)| unit(path, text)).collect(), settings: Vec::new(), cache: Arc::default() }
    }

    /// Changes the text of a file where it stands, or adds it after the others.
    fn write(&mut self, path: &str, text: &str) {
        match self.units.iter_mut().find(|known| known.path() == path) {
            Some(known) => *known = unit(path, text),
            None => self.units.push(unit(path, text)),
        }
    }

    fn remove(&mut self, path: &str) {
        self.units.retain(|known| known.path() != path);
    }

    /// Analyses with the cache, checks that a run without one knows the same, and gives what the
    /// run knows and what it parsed.
    fn run(&self) -> (Known, Vec<String>) {
        let (known, parses) = analyse(&self.units, &self.settings, Some(&self.cache), "1");
        let (fresh, _) = analyse(&self.units, &self.settings, None, "1");
        assert_eq!(known, fresh, "with and without a cache");
        (known, parses)
    }
}

const ORDER: &str = "namespace Shop.Models;\n\npublic partial class Order\n{\n    public const string Prefix = \"a\" + Sizes.Suffix;\n    public int Id;\n    public class Line { public int Count; }\n}\n";
const ORDER_PART: &str = "namespace Shop.Models;\n\npublic partial class Order\n{\n    public Money Total() => default;\n    public static explicit operator Money(Order order) => default;\n}\n";
const MONEY: &str = "namespace Shop.Models;\n\npublic struct Money { }\n\ninternal static class Sizes { public const string Suffix = \"b\"; }\n\npublic class Entity { public string Name => \"e\"; }\n";
const GLOBALS: &str = "global using Shop.Models;\n";
const APP: &str = "namespace Shop.App\n{\n    using L = System.Collections.Generic.List<int>;\n\n    class Service\n    {\n        private L sizes;\n\n        void Run(Order order, Order.Line line)\n        {\n            var total = order.Total();\n            var cast = (Money)order;\n            var key = Order.Prefix;\n            var name = order.Name;\n        }\n    }\n}\n";

fn sample() -> Project {
    Project::new(&[("Order.cs", ORDER), ("Order.Part.cs", ORDER_PART), ("Money.cs", MONEY), ("Globals.cs", GLOBALS), ("App.cs", APP)])
}

const ALL: [&str; 5] = ["Order.cs", "Order.Part.cs", "Money.cs", "Globals.cs", "App.cs"];

#[test]
fn a_first_run_parses_each_file_once_an_unchanged_run_none_and_an_edit_only_its_file() {
    let mut project = sample();
    let (cold, parses) = project.run();
    assert_eq!(parses, once(&ALL));
    assert_eq!(project.cache.entries().len(), ALL.len());
    let (warm, parses) = project.run();
    assert_eq!((warm, parses), (cold, Vec::new()));
    project.write("Money.cs", &format!("// a note\n{MONEY}"));
    assert_eq!(project.run().1, once(&["Money.cs"]));
}

/// The edits of a sequence: a file and its new text, none to remove it, and the files it parses.
type Edit<'a> = (&'a str, &'a str, Option<&'a str>, &'a [&'a str]);

#[test]
fn warm_and_cold_runs_know_the_same_after_every_edit() {
    let mut project = sample();
    let (base, _) = project.run();
    let part_moved = ORDER.replace("    public int Id;\n", "    public int Id;\n    public Money Total() => default;\n");
    let renamed = MONEY.replace("namespace Shop.Models;", "namespace Shop.Values;");
    let based = ORDER.replace("public partial class Order", "public partial class Order : Entity");
    let constant = MONEY.replace("Suffix = \"b\"", "Suffix = \"c\"");
    let no_operator = ORDER_PART.replace("    public static explicit operator Money(Order order) => default;\n", "");
    let visible = format!("[assembly: System.Runtime.CompilerServices.InternalsVisibleTo(\"Tests\")]\n{GLOBALS}");
    let nested = ORDER.replace("public class Line { public int Count; }", "public class Line { public int Count; public class Tag<T> { } }");
    let extra = "namespace Shop.Models;\n\npublic partial class Order\n{\n    public string Name => \"n\";\n}\n";
    let edits: [Edit; 13] = [
        ("part removed", "Order.Part.cs", Some("namespace Shop.Models;\n"), &["Order.Part.cs"]),
        ("part moved", "Order.cs", Some(&part_moved), &["Order.cs"]),
        ("part back", "Order.Part.cs", Some(ORDER_PART), &[]),
        ("global using removed", "Globals.cs", Some(""), &["Globals.cs"]),
        ("global using added", "Globals.cs", Some(GLOBALS), &[]),
        ("namespace renamed", "Money.cs", Some(&renamed), &["Money.cs"]),
        ("base class changed", "Order.cs", Some(&based), &["Order.cs"]),
        ("constant changed", "Money.cs", Some(&constant), &["Money.cs"]),
        ("conversion operator removed", "Order.Part.cs", Some(&no_operator), &["Order.Part.cs"]),
        ("internals visible", "Globals.cs", Some(&visible), &["Globals.cs"]),
        ("nested type added", "Order.cs", Some(&nested), &["Order.cs"]),
        ("file added", "Extra.cs", Some(extra), &["Extra.cs"]),
        ("file removed", "Extra.cs", None, &[]),
    ];
    let mut before = base;
    for (what, path, text, parsed) in edits {
        match text {
            Some(text) => project.write(path, text),
            None => project.remove(path),
        }
        let (known, parses) = project.run();
        assert_eq!(parses, once(parsed), "{what}");
        assert_ne!(known.digest, before.digest, "{what}: the edit changes what the project declares");
        before = known;
    }
    project.units.reverse();
    let (_, parses) = project.run();
    assert_eq!(parses, Vec::<String>::new(), "another order of the files");
}

#[test]
fn a_file_with_diagnostics_is_parsed_in_every_run_and_stored_once_repaired() {
    let mut project = sample();
    let (base, _) = project.run();
    let broken = "namespace Shop.Models;\n\npublic struct Money {{{ )\n";
    assert!(!CSharpFrontend.parse(&unit("Money.cs", broken)).diagnostics.is_empty());
    project.write("Money.cs", broken);
    assert_eq!(project.run().1, once(&["Money.cs"]));
    assert_eq!(project.run().1, once(&["Money.cs"]), "it is not remembered");
    assert_eq!(project.cache.entries().len(), ALL.len(), "nothing is stored for it");
    project.write("Money.cs", &format!("// repaired\n{MONEY}"));
    assert_eq!(project.run().1, once(&["Money.cs"]));
    let (repaired, parses) = project.run();
    assert_eq!(parses, Vec::<String>::new());
    assert_eq!(repaired.digest, base.digest);
}

/// A constant of `operators` additions, which nest to the left, and a use of it in another file.
fn summed(operators: usize) -> Project {
    let sum = format!("namespace Shop;\n\npublic static class Sums\n{{\n    public const int Total = 1{};\n    public const string Tag = \"t\";\n}}\n", " + 1".repeat(operators));
    Project::new(&[("Sums.cs", &sum), ("Use.cs", "namespace Shop;\n\nclass Use\n{\n    int Run()\n    {\n        const string Copy = Sums.Tag;\n        return Copy.Length;\n    }\n}\n")])
}

#[test]
fn a_file_that_nests_deeper_than_an_entry_holds_is_parsed_in_every_run() {
    let (shallow, deep) = (summed(32), summed(200));
    assert_eq!(shallow.run().1, once(&["Sums.cs", "Use.cs"]));
    assert_eq!(shallow.run().1, Vec::<String>::new());
    let (cold, parses) = deep.run();
    assert_eq!(parses, once(&["Sums.cs", "Use.cs"]));
    assert_eq!(deep.cache.entries().len(), 1, "no entry for the deep file");
    let (warm, parses) = deep.run();
    assert_eq!(parses, once(&["Sums.cs"]));
    assert_eq!(warm, cold);
    let facts = format!("{:?}", warm.files["Use.cs"].0);
    assert!(facts.contains("constant: Some(Text(\"t\"))"), "what the deep file declares is read: {facts}");
}

#[test]
fn a_damaged_entry_is_built_and_written_again() {
    let project = Project::new(&[("Order.cs", ORDER)]);
    project.run();
    let entries = project.cache.entries();
    let (key, text) = entries.iter().next().expect("one entry");
    assert_eq!(entries.len(), 1);
    // The last one has the digest of its body, which is no declarations.
    let sealed = StoredDeclarations::new("1").seal("no declarations");
    for damaged in ["", &text[..text.len() / 2], &format!("{text}0;"), &text.replacen("Order", "Other", 1), &sealed] {
        project.cache.write(key, damaged);
        assert_eq!(project.run().1, once(&["Order.cs"]), "{damaged}");
        assert_eq!(project.cache.entries(), entries);
    }
}

#[test]
fn another_release_reads_no_older_entry_and_without_a_cache_or_entries_nothing_is_kept() {
    let project = sample();
    let (_, cold) = analyse(&project.units, &[], Some(&project.cache), "1");
    let (_, other) = analyse(&project.units, &[], Some(&project.cache), "2");
    assert_eq!((other, cold), (once(&ALL), once(&ALL)));
    let (_, uncached) = analyse(&project.units, &[], None, "1");
    assert_eq!(uncached, once(&ALL));
    let cache = Arc::new(MemoryCache::default());
    let context = ProjectContext::new(project.units.clone(), BTreeMap::new(), Arc::new(CSharpFrontend), Arc::new(WorkLimit::serial())).with_cache(Arc::clone(&cache) as Arc<dyn AnalysisCache>);
    assert!(CSharpTypeFacts::new().for_project(&context).is_some());
    assert!(cache.entries().is_empty(), "facts without entries keep nothing");
}

const LOGGED: &str = "namespace App;\n\nclass Job\n{\n    void Run(List<int> items, ILogger log, Widget widget, HttpContext context) { }\n}\n";
const WIDGET: &str = "namespace Lib;\n\npublic class Widget { }\n\ninternal class Hidden { }\n";

/// Entries written for plain projects are read under `settings`, which the key does not hold, and
/// the run knows what a run without a cache knows.
fn under(settings: ProjectSettings) -> (Known, Known) {
    let mut project = Project::new(&[("Job.cs", LOGGED), ("Widget.cs", WIDGET)]);
    let (plain, _) = project.run();
    project.settings = vec![settings];
    let (changed, parses) = project.run();
    assert_eq!(parses, Vec::<String>::new());
    (plain, changed)
}

fn web() -> ProjectSettings {
    ProjectSettings { sdk: Some("Microsoft.NET.Sdk.Web".to_owned()), target_frameworks: vec!["net8.0".to_owned()], ..ProjectSettings::default() }
}

fn flagged(flag: ProjectFlag) -> ProjectSettings {
    ProjectSettings { flags: ProjectFlags::default().with(flag, true), ..web() }
}

#[test]
fn the_implicit_usings_of_the_project_are_applied_to_stored_entries() {
    let (plain, changed) = under(flagged(ProjectFlag::ImplicitUsings));
    assert_ne!(changed.files["Job.cs"].0, plain.files["Job.cs"].0);
}

#[test]
fn the_using_items_of_the_project_are_applied_to_stored_entries() {
    let (plain, changed) = under(ProjectSettings { usings: vec!["Lib".to_owned()], ..web() });
    assert_ne!(changed.files["Job.cs"].0, plain.files["Job.cs"].0);
}

#[test]
fn the_target_framework_of_the_project_is_applied_to_stored_entries() {
    let (plain, changed) = under(ProjectSettings { target_frameworks: vec!["net48".to_owned()], ..web() });
    assert_ne!(changed.digest, plain.digest);
}

#[test]
fn the_internals_visible_item_of_the_project_is_applied_to_stored_entries() {
    let (plain, changed) = under(flagged(ProjectFlag::InternalsVisible));
    assert_ne!(changed.digest, plain.digest);
}

#[test]
fn the_assembly_attributes_of_the_project_are_applied_to_stored_entries() {
    let (_, changed) = under(web());
    let attributes = ProjectSettings { assembly_attributes: vec!["System.CLSCompliantAttribute".to_owned()], ..web() };
    let (_, added) = under(attributes);
    assert_ne!(added.files["Job.cs"].1, changed.files["Job.cs"].1);
}

fn csharp_files(dir: &Path, root: &Path, units: &mut Vec<SourceUnit>) {
    let mut entries: Vec<PathBuf> = std::fs::read_dir(dir).expect("directory").flatten().map(|entry| entry.path()).collect();
    entries.sort();
    for path in entries {
        if path.is_dir() {
            csharp_files(&path, root, units);
        } else if path.extension().is_some_and(|extension| extension == "cs") {
            let Ok(text) = std::fs::read_to_string(&path) else { continue };
            let name = path.strip_prefix(root).expect("below root").to_string_lossy().replace('\\', "/");
            units.push(unit(&name, &text));
        }
    }
}

#[test]
fn the_stored_declarations_of_the_corpora_give_the_fresh_digest_and_facts() {
    if std::env::var_os("WARD_CORPUS_CSHARP").is_none() {
        return;
    }
    let corpus = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/corpus/out/csharp");
    let settings = [ProjectSettings { flags: ProjectFlags::default().with(ProjectFlag::ImplicitUsings, true), ..web() }];
    let mut folders: Vec<PathBuf> = std::fs::read_dir(&corpus).expect("corpus").flatten().map(|entry| entry.path()).collect();
    folders.sort();
    for root in folders {
        let mut units = Vec::new();
        csharp_files(&root, &root, &mut units);
        let cache = Arc::new(MemoryCache::default());
        let (cold, _) = analyse(&units, &settings, Some(&cache), "1");
        let (warm, parses) = analyse(&units, &settings, Some(&cache), "1");
        let (fresh, _) = analyse(&units, &settings, None, "1");
        assert!(cold == fresh, "{}: a cold run differs", root.display());
        assert!(warm.digest == fresh.digest, "{}: the digest differs", root.display());
        let differing: Vec<&String> = fresh.files.iter().filter(|(path, facts)| warm.files.get(*path) != Some(facts)).map(|(path, _)| path).collect();
        assert!(differing.is_empty(), "{}: the facts differ: {differing:?}", root.display());
        assert_eq!(units.len() - cache.entries().len(), parses.len(), "only the files that are never stored are parsed again");
        eprintln!("{}: {} files compared, {} parsed again", root.display(), units.len(), parses.len());
    }
}

#[test]
fn an_equality_operator_of_another_file_is_read_from_the_stored_entries() {
    let calls = |known: &Known| {
        let (facts, _) = &known.files["Guard.cs"];
        let mut all = Vec::new();
        spans(&CSharpFrontend.parse(&unit("Guard.cs", GUARD)).tree, &mut all);
        all.iter().filter_map(|span| facts.call_target(span)).filter(|call| call.name == "op_Equality").count()
    };
    let mut project = Project::new(&[("Guard.cs", GUARD), ("Price.cs", "public class Price : Amount { }\n"), ("Amount.cs", "public class Amount { }\n")]);
    assert_eq!(calls(&project.run().0), 0);
    project.write("Amount.cs", "public class Amount { public static bool operator ==(Amount a, Amount b) => true; }\n");
    let (known, parses) = project.run();
    assert!(calls(&known) > 0);
    assert_eq!(parses, once(&["Amount.cs"]));
    let (again, parses) = project.run();
    assert!(calls(&again) > 0 && parses.is_empty(), "read from the store");
    project.write("Amount.cs", "public class Amount { }\n");
    assert_eq!(calls(&project.run().0), 0);
}
