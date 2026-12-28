//! #1406: warm and cold runs after the methods of a called file change.
use crate::configuration;
use crate::edited_project::Project;
use crate::method_edits;

/// #1406: methods added, changed, renamed and removed and a call cycle closed and opened in a
/// file that the sink file calls: the rules share one project pass, and a warm run reports what a
/// cold one does.
#[test]
fn warm_and_cold_runs_agree_after_methods_of_a_called_file_change() {
    for language in &method_edits::METHOD_EDITS {
        let name = language.name;
        let files = [language.fixed, &[language.caller, (language.steps, language.base)]].concat();
        let warm = Project::new(&files);
        for (path, text) in &configuration(language.glob, language.rule) {
            warm.write(path, text);
        }
        let (base, _) = warm.check();
        assert!(!base.is_empty(), "{name}: the base project finds the flow");
        for (step, text) in language.edits {
            warm.write(language.steps, text);
            let (found, _) = warm.check();
            assert_eq!(found, warm.cold().check().0, "{name}, {step}: warm and cold differ");
            if step == method_edits::CLEAN {
                assert!(found.is_empty(), "{name}, {step}: no flow is left: {found:?}");
            }
        }
    }
}
