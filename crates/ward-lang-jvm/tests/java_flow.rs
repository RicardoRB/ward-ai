//! The control-flow dump of every Java fixture equals the committed golden of the Java
//! `ControlFlowDump`.

mod golden_dump;

use golden_dump::every_fixture_gives_its_golden;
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
    every_fixture_gives_its_golden("lang-jvm/cfg/java", ".java", ".cfg", flow_of);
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

/// The constants of a type are read once and shared by its methods, so methods that stand beside
/// 3,000 constants cost about what they cost in a type of their own. Reading the constants for
/// every method costs a match of a pattern for each pair, 3,000,000 here. The two sources hold the
/// same methods and constants, so the comparison does not depend on the speed of the machine.
#[test]
fn the_constants_of_a_type_are_read_once_for_all_its_methods() {
    let (methods, constants) = (1000, 3000);
    let fields: String = (0..constants)
        .map(|index| format!("static final String C{index} = \"value{index}\";\n"))
        .collect();
    let bodies: String = (0..methods)
        .map(|index| {
            format!("void m{index}(String v) {{ if (!C{index}.equals(v)) {{ return; }} sink(v); }}\n")
        })
        .collect();
    let timed = |source: String| {
        let started = std::time::Instant::now();
        let dump = flow_of(&source);
        (started.elapsed(), dump)
    };
    let (apart, _) = timed(format!("class Constants {{\n{fields}}}\nclass Methods {{\n{bodies}}}\n"));
    let (together, dump) = timed(format!("class Methods {{\n{fields}{bodies}}}\n"));
    assert_eq!(dump.matches("graph Methods#m").count(), methods);
    // Every method compares with a constant of the type, so each one marks its value as checked.
    assert_eq!(dump.matches("<allow-listed>").count(), methods);
    assert!(together < apart * 5, "together {together:?}, apart {apart:?}");
}

/// A nested type reads its own constants and those of the types around it, and a type beside it
/// reads neither.
#[test]
fn a_type_shares_its_constants_with_the_types_inside_it_only() {
    let method = "void check(String v) { if (!KIND.equals(v)) { return; } sink(v); }";
    let marks = |source: &str| flow_of(source).matches("<allow-listed>").count();
    let inner = format!("class Outer {{ static final String KIND = \"k\"; class Inner {{ {method} }} }}");
    assert_eq!(marks(&inner), 1);
    let beside = format!(
        "class Outer {{ class First {{ static final String KIND = \"k\"; }} class Second {{ {method} }} }}"
    );
    assert_eq!(marks(&beside), 0);
}
