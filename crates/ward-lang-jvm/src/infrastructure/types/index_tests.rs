//! The index of the Java and Kotlin facts over projects in memory: what it parses, what it keeps and
//! that a warm run gives what a cold one gives.
use crate::domain::types::{JavaTypeFacts, JvmIndex, JvmLibrary, KotlinTypeFacts, ProjectIndex, probe};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::sync::{Arc, Mutex};
use ward_analysis_api::domain::ir::{AnalysisLanguage, SourceUnit, Span};
use ward_analysis_api::domain::port::{AnalysisCache, LanguageFrontend, ParseResult, ProjectContext, TypeFacts, WorkLimit};
use ward_analysis_api::domain::types::FactKind;
use ward_frontend::infrastructure::java::JavaFrontend;
use ward_frontend::infrastructure::kotlin::KotlinFrontend;

/// A cache in memory, which the corpus test of the index uses too.
#[derive(Default)]
pub(super) struct Memory(Mutex<HashMap<String, String>>);

impl AnalysisCache for Memory {
    fn read(&self, key: &str) -> Option<String> {
        self.0.lock().expect("cache").get(key).cloned()
    }

    fn write(&self, key: &str, value: &str) {
        self.0.lock().expect("cache").insert(key.to_owned(), value.to_owned());
    }
}

/// A frontend that notes the path of every file it parses.
struct Counting {
    frontend: Box<dyn LanguageFrontend>,
    parsed: Arc<Mutex<Vec<String>>>,
}

impl LanguageFrontend for Counting {
    fn parse(&self, unit: &SourceUnit) -> ParseResult {
        self.parsed.lock().expect("parsed").push(unit.path().to_owned());
        self.frontend.parse(unit)
    }
}

/// A library of the classes named, which has no class file.
struct Library(Vec<&'static str>);

impl JvmLibrary for Library {
    fn class_bytes(&self, _: &str) -> Option<Vec<u8>> {
        None
    }

    fn exists(&self, name: &str) -> bool {
        ["java.lang.Object", "java.lang.String", "java.lang.Deprecated"].contains(&name) || self.0.contains(&name)
    }
}

/// The runs of one project over one cache.
struct World {
    cache: Arc<Memory>,
    library: Vec<&'static str>,
    release: &'static str,
    parsed: Arc<Mutex<Vec<String>>>,
    java: Arc<dyn LanguageFrontend>,
    kotlin: Arc<dyn LanguageFrontend>,
}

impl World {
    fn new() -> Self {
        let parsed = Arc::new(Mutex::new(Vec::new()));
        let java = Arc::new(Counting { frontend: Box::new(JavaFrontend), parsed: Arc::clone(&parsed) });
        let kotlin = Arc::new(Counting { frontend: Box::new(KotlinFrontend), parsed: Arc::clone(&parsed) });
        Self { cache: Arc::default(), library: Vec::new(), release: "1", parsed, java, kotlin }
    }

    fn context(&self, files: &[(&str, &str)], frontend: &Arc<dyn LanguageFrontend>) -> ProjectContext {
        let units = files.iter().map(|(path, text)| unit(path, text)).collect();
        let limit = Arc::new(WorkLimit::new(3).expect("threads"));
        ProjectContext::new(units, BTreeMap::new(), Arc::clone(frontend), limit).with_cache(Arc::clone(&self.cache) as Arc<dyn AnalysisCache>)
    }

    fn library(&self) -> Arc<dyn JvmLibrary> {
        Arc::new(Library(self.library.clone()))
    }

    fn index(&self, files: &[(&str, &str)]) -> Arc<ProjectIndex> {
        JvmIndex::new(self.library(), self.release).of_project(&self.context(files, &self.java), &self.java, &self.kotlin)
    }

    /// The paths parsed since the last call, sorted.
    fn parsed(&self) -> Vec<String> {
        let mut paths = std::mem::take(&mut *self.parsed.lock().expect("parsed"));
        paths.sort();
        paths
    }

    /// What a run over `files` gives, which must be what a run with nothing stored gives; with the
    /// paths the first of the two parsed.
    fn run(&self, files: &[(&str, &str)]) -> (Models, Vec<String>) {
        self.parsed();
        let warm = self.models(files);
        let parsed = self.parsed();
        let cold = Self { library: self.library.clone(), ..Self::new() }.models(files);
        assert_eq!(warm, cold, "a warm run gives what a cold run gives");
        (warm, parsed)
    }

    /// The classes of the project, its digest and what each file declares.
    fn models(&self, files: &[(&str, &str)]) -> Models {
        let index = self.index(files);
        Models { classes: probe::classes(&index), digest: index.digest(), files: self.entries(files) }
    }

    fn entries(&self, sources: &[(&str, &str)]) -> BTreeMap<String, String> {
        let before = self.parsed.lock().expect("parsed").len();
        let read = probe::entries(&self.context(sources, &self.java), &self.library(), &self.java, &self.kotlin, self.release);
        // The entries are a second reading of the same project, which is not part of what a run parsed.
        self.parsed.lock().expect("parsed").truncate(before);
        read.into_iter().map(|(path, file)| (path, file.declares)).collect()
    }
}

#[derive(Debug, PartialEq, Eq)]
struct Models {
    classes: BTreeMap<String, String>,
    digest: String,
    files: BTreeMap<String, String>,
}

impl Models {
    fn class(&self, name: &str) -> &str {
        self.classes.get(name).map_or("", String::as_str)
    }
}

fn unit(path: &str, text: &str) -> SourceUnit {
    let language = if path.ends_with(".kt") { AnalysisLanguage::Kotlin } else { AnalysisLanguage::Java };
    SourceUnit::new(path, language, text).expect("unit")
}

const USE_JAVA: (&str, &str) = ("src/a/Use.java", "package a;\nimport b.*;\nclass Use { Widget held; Widget get() { return held; } }\n");
const USE_KOTLIN: (&str, &str) = ("src/a/Holder.kt", "package a\nimport b.Widget\nclass Holder { fun get(w: Widget): Widget = w }\n");
const OTHER_JAVA: (&str, &str) = ("src/a/Other.java", "package a;\nclass Other { int size() { return 1; } }\n");
const OTHER_KOTLIN: (&str, &str) = ("src/a/Plain.kt", "package a\nclass Plain { val size: Int = 1 }\n");
const WIDGET_JAVA: (&str, &str) = ("src/b/Widget.java", "package b;\npublic class Widget { }\n");
const WIDGET_KOTLIN: (&str, &str) = ("src/b/Widget.kt", "package b\nclass Widget\n");

/// A Java project, a Kotlin project and one with both, each with a file that names `b.Widget`, one
/// that does not and the file that declares it.
fn projects() -> [[(&'static str, &'static str); 3]; 4] {
    [
        [USE_JAVA, OTHER_JAVA, WIDGET_JAVA],
        [USE_KOTLIN, OTHER_KOTLIN, WIDGET_KOTLIN],
        [USE_JAVA, OTHER_KOTLIN, WIDGET_KOTLIN],
        [USE_KOTLIN, OTHER_JAVA, WIDGET_JAVA],
    ]
}

#[test]
fn an_unchanged_project_is_not_parsed_and_an_edited_file_is_parsed_alone() {
    for project in projects() {
        let world = World::new();
        let (first, parsed) = world.run(&project);
        assert_eq!(parsed.len(), 3, "{project:?}");
        let (second, parsed) = world.run(&project);
        assert_eq!(parsed, Vec::<String>::new(), "{project:?}");
        assert_eq!(first, second);

        let mut edited = project;
        let text = format!("{}// a comment\n", project[1].1);
        edited[1].1 = &text;
        let (third, parsed) = world.run(&edited);
        assert_eq!(parsed, [project[1].0]);
        assert_eq!(third.digest, first.digest, "a comment changes no declaration");
    }
}

#[test]
fn a_new_and_a_removed_class_read_again_only_the_files_that_ask_for_its_name() {
    for project in projects() {
        let world = World::new();
        let [asker, other, widget] = project;
        let (without, _) = world.run(&[asker, other]);
        let (with, parsed) = world.run(&project);
        let mut expected = [asker.0, widget.0];
        expected.sort_unstable();
        assert_eq!(parsed, expected, "{project:?}");
        assert_ne!(with.files[asker.0], without.files[asker.0], "the name resolves now");

        let (removed, parsed) = world.run(&[asker, other]);
        assert_eq!(parsed, [asker.0], "{project:?}");
        assert_eq!(removed, without);
    }
}

#[test]
fn a_class_of_the_library_that_comes_and_goes_reads_again_only_the_files_that_ask_for_it() {
    for [asker, other, _] in projects() {
        let mut world = World::new();
        let (without, _) = world.run(&[asker, other]);
        world.library = vec!["b.Widget"];
        let (with, parsed) = world.run(&[asker, other]);
        assert_eq!(parsed, [asker.0]);
        assert_ne!(with.files[asker.0], without.files[asker.0]);

        world.library = Vec::new();
        let (left, parsed) = world.run(&[asker, other]);
        assert_eq!(parsed, [asker.0]);
        assert_eq!(left, without);
    }
}

#[test]
fn a_class_moved_between_files_parses_the_two_files() {
    let world = World::new();
    let both = [USE_JAVA, ("src/b/One.java", "package b;\nclass Widget { }\nclass One { }\n"), ("src/b/Two.java", "package b;\nclass Two { }\n")];
    world.run(&both);
    let moved = [USE_JAVA, ("src/b/One.java", "package b;\nclass One { }\n"), ("src/b/Two.java", "package b;\nclass Two { }\nclass Widget { int n; }\n")];

    let (models, parsed) = world.run(&moved);

    assert_eq!(parsed, ["src/b/One.java", "src/b/Two.java"]);
    assert!(models.class("b.Widget").contains("name: \"n\""));
}

#[test]
fn the_file_at_the_layout_path_wins_a_name_two_files_declare_until_it_is_deleted() {
    for (winner, loser) in [(WIDGET_JAVA.0, "src/z/Copy.java"), (WIDGET_KOTLIN.0, "src/z/Copy.kt"), (WIDGET_JAVA.0, "src/b/Widget.kt")] {
        let declares = |path: &str, field: &str| {
            if path.ends_with(".kt") { format!("package b\nclass Widget {{ val {field}: Int = 0 }}\n") } else { format!("package b;\npublic class Widget {{ int {field}; }}\n") }
        };
        let world = World::new();
        let (first, second) = (declares(winner, "won"), declares(loser, "lost"));
        let (models, _) = world.run(&[(winner, &first), (loser, &second)]);
        assert!(models.class("b.Widget").contains("won"), "{winner} {loser}");
        let (reversed, parsed) = world.run(&[(loser, &second), (winner, &first)]);
        assert_eq!((parsed, &reversed), (Vec::new(), &models), "the order of the units does not matter");

        let edited = declares(winner, "again");
        let (models, parsed) = world.run(&[(winner, &edited), (loser, &second)]);
        assert_eq!(parsed, [winner]);
        assert!(models.class("b.Widget").contains("again"));

        let (models, parsed) = world.run(&[(loser, &second)]);
        assert_eq!(parsed, Vec::<String>::new());
        assert!(models.class("b.Widget").contains("lost"));
    }
}

#[test]
fn an_edited_package_info_changes_the_annotations_of_the_other_files_without_parsing_them() {
    let world = World::new();
    let info = "src/a/package-info.java";
    let plain = [(info, "package a;\n"), OTHER_JAVA, OTHER_KOTLIN];
    let (before, _) = world.run(&plain);
    let marked = [(info, "@org.jspecify.annotations.NullMarked\npackage a;\n"), OTHER_JAVA, OTHER_KOTLIN];

    let (after, parsed) = world.run(&marked);

    assert_eq!(parsed, [info]);
    assert!(after.class("a.Other").contains("NullMarked"));
    assert!(!after.class("a.Plain").contains("NullMarked"), "a Kotlin class takes nothing from the package");
    assert_eq!(after.files[OTHER_JAVA.0], before.files[OTHER_JAVA.0]);
    assert_ne!(after.digest, before.digest);
}

#[test]
fn a_file_with_diagnostics_is_parsed_in_every_run_until_it_is_repaired() {
    for (path, sound, broken) in [
        ("src/a/Cart.java", "package a;\nclass Cart { int n; }\n", "package a;\nclass Cart { int n; \n"),
        ("src/a/Cart.kt", "package a\nclass Cart { val n: Int = 0 }\n", "package a\nclass Cart { val n: Int = \n"),
    ] {
        let world = World::new();
        world.run(&[(path, sound), OTHER_JAVA]);
        assert_eq!(world.run(&[(path, broken), OTHER_JAVA]).1, [path]);
        assert_eq!(world.run(&[(path, broken), OTHER_JAVA]).1, [path], "nothing is stored for a broken file");
        let repaired = format!("{sound}// repaired\n");
        assert_eq!(world.run(&[(path, &repaired), OTHER_JAVA]).1, [path]);
        assert_eq!(world.run(&[(path, &repaired), OTHER_JAVA]).1, Vec::<String>::new());
    }
}

#[test]
fn another_release_reads_no_entry() {
    let mut world = World::new();
    world.run(&[USE_JAVA, OTHER_KOTLIN]);
    world.release = "2";

    let (_, parsed) = world.run(&[USE_JAVA, OTHER_KOTLIN]);

    assert_eq!(parsed, [OTHER_KOTLIN.0, USE_JAVA.0]);
}

#[test]
fn the_digest_follows_members_supertypes_annotations_constants_and_modifiers_and_not_the_order_of_units() {
    let digest = |text: &str| {
        let world = World::new();
        let files = [("src/a/Cart.java", text), OTHER_KOTLIN, OTHER_JAVA];
        let (cold, _) = world.run(&files);
        let (warm, _) = world.run(&files);
        let (reversed, _) = world.run(&[OTHER_JAVA, OTHER_KOTLIN, files[0]]);
        assert_eq!(warm.digest, cold.digest);
        assert_eq!(reversed.digest, cold.digest);
        cold.digest
    };
    let base = "package a;\nclass Cart { static final int PORT = 1; void run() { } }\n";
    let first = digest(base);

    for changed in [
        "package a;\nclass Cart { static final int PORT = 1; void run() { } void stop() { } }\n",
        "package a;\nclass Cart extends Other { static final int PORT = 1; void run() { } }\n",
        "package a;\n@Deprecated class Cart { static final int PORT = 1; void run() { } }\n",
        "package a;\nclass Cart { static final int PORT = 2; void run() { } }\n",
        "package a;\npublic class Cart { static final int PORT = 1; void run() { } }\n",
    ] {
        assert_ne!(digest(changed), first, "{changed}");
    }
}

/// The type of the last `held` of the Java file `text`.
fn held(facts: &dyn TypeFacts, path: &str, text: &str) -> Option<String> {
    let start = text.rfind("held").expect("held");
    let span = Span::from_byte_range(text, start..start + 4).expect("span");
    let found = facts.facts_of(&unit(path, text), std::slice::from_ref(&span), &BTreeSet::from([FactKind::Type]));
    found.type_of(&span).map(|ty| ty.name.clone())
}

#[test]
fn java_and_kotlin_facts_parse_each_file_once_and_a_stored_one_when_its_facts_are_asked() {
    let world = World::new();
    let files = [USE_JAVA, USE_KOTLIN, WIDGET_KOTLIN];
    let facts = |world: &World| {
        let index = Arc::new(JvmIndex::new(world.library(), "1"));
        let java = JavaTypeFacts::sharing(Arc::clone(&index), Arc::clone(&world.kotlin)).for_project(&world.context(&files, &world.java)).expect("java");
        let kotlin = KotlinTypeFacts::sharing(index, Arc::clone(&world.java)).for_project(&world.context(&files, &world.kotlin)).expect("kotlin");
        assert_eq!(java.project_digest(), kotlin.project_digest());
        (java, kotlin)
    };
    let (java, _kotlin) = facts(&world);
    assert_eq!(held(java.as_ref(), USE_JAVA.0, USE_JAVA.1).as_deref(), Some("b.Widget"));
    let mut every: Vec<&str> = files.iter().map(|(path, _)| *path).collect();
    every.sort_unstable();
    assert_eq!(world.parsed(), every, "the tree the index parsed is the one facts read");

    let (java, _kotlin) = facts(&world);
    assert_eq!(world.parsed(), Vec::<String>::new());
    assert_eq!(held(java.as_ref(), USE_JAVA.0, USE_JAVA.1).as_deref(), Some("b.Widget"));
    assert_eq!(held(java.as_ref(), USE_JAVA.0, USE_JAVA.1).as_deref(), Some("b.Widget"));
    assert_eq!(world.parsed(), [USE_JAVA.0]);
}

#[test]
fn facts_say_nothing_of_a_text_the_index_did_not_read() {
    let world = World::new();
    let facts = JavaTypeFacts::new(world.library(), Arc::clone(&world.kotlin)).for_project(&world.context(&[USE_JAVA, WIDGET_JAVA], &world.java)).expect("facts");
    let other = format!("// moved\n{}", USE_JAVA.1);

    assert_eq!(held(facts.as_ref(), USE_JAVA.0, &other), None);
    assert_eq!(held(facts.as_ref(), "src/a/Unknown.java", USE_JAVA.1), None);
}

#[test]
fn java_and_kotlin_facts_over_a_given_tree_parse_nothing_and_answer_as_facts_that_parse() {
    let cases = [([USE_JAVA, WIDGET_JAVA], USE_JAVA, "held", false), ([USE_KOTLIN, WIDGET_KOTLIN], USE_KOTLIN, "w", true)];
    for (files, unit_file, name, kotlin) in cases {
        let world = World::new();
        let (path, text) = unit_file;
        let at = text.rfind(name).expect("use of the name");
        let span = Span::from_byte_range(text, at..at + name.len()).expect("span");
        let kinds = BTreeSet::from([FactKind::Type]);
        // The second index is read from the cache, so it keeps no tree.
        let facts = || {
            let index = Arc::new(JvmIndex::new(world.library(), "1"));
            if kotlin {
                KotlinTypeFacts::sharing(index, Arc::clone(&world.java)).for_project(&world.context(&files, &world.kotlin)).expect("kotlin")
            } else {
                JavaTypeFacts::sharing(index, Arc::clone(&world.kotlin)).for_project(&world.context(&files, &world.java)).expect("java")
            }
        };
        let tree = if kotlin { KotlinFrontend.parse(&unit(path, text)).tree } else { JavaFrontend.parse(&unit(path, text)).tree };
        let _kept = facts();
        let cached = facts();
        world.parsed();
        let given = cached.facts_in(&unit(path, text), Some(&tree), &[span], &kinds);
        assert_eq!(world.parsed(), Vec::<String>::new(), "{path}");
        let parsing = facts();
        assert_eq!(given.type_of(&span).map(|ty| ty.name.as_str()), Some("b.Widget"), "{path}");
        assert_eq!(given.at(&span), parsing.facts_of(&unit(path, text), &[span], &kinds).at(&span), "{path}");
        assert_eq!(world.parsed(), [path]);
    }
}
