//! `close-resource` over the native type facts of the JDK that runs the tests, read as the
//! project's release declares the JDK classes (#1205): `java.lang.Process` is `Closeable` only
//! from Java 26, so a project on 21 is not asked to close one, while its streams still are.
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;
use ward_analysis_api::domain::ir::{AnalysisLanguage, SourceUnit, Span, SyntaxNode};
use ward_analysis_api::domain::port::{LanguageFrontend, TypeFacts};
use ward_analysis_api::domain::types::FactKind;
use ward_analysis_engine::domain::check::RuleCheck;
use ward_frontend::infrastructure::java::JavaFrontend;
use ward_frontend::infrastructure::kotlin::KotlinFrontend;
use ward_lang_jvm::domain::checks::resources::close_resource::{self, Resources};
use ward_lang_jvm::domain::checks::finder_checks::TypedHitCheck;
use ward_lang_jvm::domain::types::{JavaTypeFacts, JvmLibrary};
use ward_lang_jvm::infrastructure::types::{jdk_for_release, JdkImage, ReleaseLibrary};

const SOURCE: &str = r#"import java.io.FileInputStream;
import java.io.IOException;
import java.util.concurrent.TimeUnit;

public class Runner {
    void stop(String name) throws IOException, InterruptedException {
        Process kill = new ProcessBuilder("docker", "kill", name).start();
        kill.waitFor(10, TimeUnit.SECONDS);
    }

    void exec(String command) throws IOException, InterruptedException {
        Process run = Runtime.getRuntime().exec(new String[] {command});
        run.waitFor();
    }

    int read(String path) throws IOException {
        FileInputStream in = new FileInputStream(path);
        return in.read();
    }
}
"#;

fn spans_of(node: &SyntaxNode, into: &mut BTreeSet<Span>) {
    into.insert(node.span);
    node.children.iter().for_each(|child| spans_of(child, into));
}

/// The names `close-resource`, as the bundled rule sets it up, reports in `SOURCE` over `library`.
fn reported(library: Arc<dyn JvmLibrary>) -> Vec<String> {
    let unit = SourceUnit::new("Runner.java", AnalysisLanguage::Java, SOURCE).expect("unit");
    let tree = JavaFrontend.parse(&unit).tree;
    let mut spans = BTreeSet::new();
    spans_of(&tree, &mut spans);
    let trees = BTreeMap::from([(unit.path().to_owned(), tree.clone())]);
    let kinds = BTreeSet::from([FactKind::Type, FactKind::Members]);
    let facts = JavaTypeFacts::new(library, Arc::new(KotlinFrontend))
        .of(trees, &BTreeMap::new())
        .facts_of(&unit, &spans.into_iter().collect::<Vec<_>>(), &kinds);
    let resources = Resources {
        types: BTreeSet::from(["java.lang.AutoCloseable".to_owned()]),
        ignored: BTreeSet::new(),
        created_here: false,
        exception_path: false,
    };
    let check = TypedHitCheck::new("{value}".to_owned(), close_resource::need(), close_resource::close_resource(resources));
    check.matches_typed(&tree, &unit, &facts).into_iter().map(|hit| hit.message).collect()
}

#[test]
fn a_project_on_release_21_is_not_asked_to_close_a_process_but_still_a_stream() {
    let library = jdk_for_release(Some(21)).expect("a JDK to read classes from");
    assert_eq!(reported(library), ["in"]);
}

#[test]
fn a_project_on_release_26_is_asked_to_close_a_process_when_the_jdk_knows_that_release() {
    let (image, home) = JdkImage::with_home().expect("a JDK to read classes from");
    let image: Arc<dyn JvmLibrary> = Arc::new(image);
    // shortcut: a JDK older than 26 has no Java 26 signatures to read; the case runs on JDK 26+.
    let Some(java26) = ReleaseLibrary::open(image, &home.join("lib").join("ct.sym"), 26) else {
        return;
    };
    assert_eq!(reported(Arc::new(java26)), ["kill", "run", "in"]);
}
