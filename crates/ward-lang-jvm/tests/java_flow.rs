//! The control-flow dump of every Java fixture equals the committed golden of the Java
//! `ControlFlowDump`.

use std::fs;
use std::path::Path;
use ward_analysis_api::domain::ir::{AnalysisLanguage, SourceUnit, render_control_flow};
use ward_analysis_api::domain::port::{ControlFlowLowering, LanguageFrontend};
use ward_frontend::infrastructure::java::JavaFrontend;
use ward_lang_jvm::domain::flow::JavaControlFlow;

fn flow_of(source: &str) -> String {
    let unit = SourceUnit::new("A.java", AnalysisLanguage::Java, source).unwrap();
    let tree = JavaFrontend.parse(&unit).tree;
    let result = JavaControlFlow.lower(&unit, &tree);
    assert!(result.failures.is_empty(), "{:?}", result.failures);
    result
        .graphs
        .iter()
        .map(|graph| format!("{}\n", render_control_flow(graph)))
        .collect()
}

#[test]
fn every_fixture_gives_the_java_dump() {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../ward-lang-jvm/src/test/resources/cfg/java");
    let mut names: Vec<String> = fs::read_dir(&folder)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .filter(|name| name.ends_with(".java"))
        .collect();
    names.sort();
    assert!(!names.is_empty());
    for name in names {
        let source = fs::read_to_string(folder.join(&name)).unwrap();
        let golden = fs::read_to_string(folder.join(name.replace(".java", ".cfg"))).unwrap();
        assert_eq!(flow_of(&source), golden, "{name}");
    }
}

/// A large file lowers in about linear time: the sites of its arguments, literals, stores and
/// concatenations read patterns compiled once, not once per node.
#[test]
fn a_file_with_many_calls_and_literals_lowers_quickly() {
    let methods = 300;
    let mut source = String::from("class Many {\nString f;\n");
    for index in 0..methods {
        source.push_str(&format!(
            "void m{index}(String v, int[] a) {{\n\
             sink(\"https://h/?q=\" + v, \"text\".getBytes(), a.length);\n\
             f = String.valueOf(v).replace(\"\\n\", \"\").replace(\"\\r\", \"\");\n\
             out.b[0] = call(\"one\", \"two\" + v, other(\"three\"));\n\
             }}\n"
        ));
    }
    source.push_str("}\n");
    let started = std::time::Instant::now();
    let dump = flow_of(&source);
    assert_eq!(dump.matches("graph Many#m").count(), methods);
    assert!(started.elapsed().as_secs() < 5, "{:?}", started.elapsed());
}

/// A type with many initialized fields lowers in about linear time: the nodes below the type read
/// its fields instead of copying them, initializers included, once per node.
#[test]
fn a_type_with_many_initialized_fields_lowers_quickly() {
    let count = 300;
    let mut source = String::from("class Wide {\n");
    for index in 0..count {
        source.push_str(&format!(
            "static final String[] F{index} = {{\"a{index}\", \"b\" + {index}, String.valueOf({index})}};\n"
        ));
    }
    for index in 0..count {
        source.push_str(&format!(
            "int m{index}(int v) {{ if (v > {index}) {{ return v + F{index}.length; }} return {index}; }}\n"
        ));
    }
    source.push_str("}\n");
    let started = std::time::Instant::now();
    let dump = flow_of(&source);
    assert_eq!(dump.matches("graph Wide#m").count(), count);
    assert!(started.elapsed().as_secs() < 5, "{:?}", started.elapsed());
}
