//! The files a computed module reference loads; the test parses a tree, which the domain unit tests cannot.
use std::collections::BTreeSet;
use ward_lang_node::domain::project::dynamic_paths::{loadable, templates};
use ward_analysis_api::domain::ir::{AnalysisLanguage, SourceUnit};
use ward_analysis_api::domain::port::LanguageFrontend;
use ward_frontend_node::infrastructure::typescript::TypeScriptFrontend;

fn loaded(source: &str) -> Vec<String> {
    let unit = SourceUnit::new("run/main.ts", AnalysisLanguage::TypeScript, source).expect("unit");
    let tree = TypeScriptFrontend.parse(&unit).tree;
    let paths: BTreeSet<String> = ["run/a.ts", "run/b.js", "run/data.json", "run/sub/c.ts", "other/d.ts"]
        .into_iter()
        .map(str::to_owned)
        .collect();
    loadable(&templates(&tree), "run/main.ts", &paths).into_iter().collect()
}

#[test]
fn a_computed_relative_reference_loads_the_files_of_its_folder() {
    assert_eq!(loaded("load(import.meta.resolve(`./${name}`));"), ["run/a.ts", "run/b.js"]);
    assert_eq!(loaded("import(`./${name}.js`);"), ["run/b.js"]);
    assert_eq!(loaded("require(`./sub/${name}`);"), ["run/sub/c.ts"]);
}

#[test]
fn a_template_that_is_not_a_relative_module_reference_loads_nothing() {
    assert!(loaded("log(`./${name}`);").is_empty());
    assert!(loaded("import(`pkg/${name}`);").is_empty());
    assert!(loaded("import(`./a.ts`);").is_empty());
    assert!(loaded("import(`${root}/a.ts`);").is_empty());
}
