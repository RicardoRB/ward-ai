//! The script of a Vue component, read through its script view.

use crate::typescript::{JAVASCRIPT, TYPESCRIPT};
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_frontend::infrastructure::typescript::{JavaScriptFrontend, TypeScriptFrontend};
use ward_frontend::infrastructure::vue::script_view;

/// The tree of a component whose only script block holds `script`.
fn shape(script: &str, attributes: &str) -> Result<SyntaxNode, (usize, usize)> {
    let component = format!("<template>\n  <p>{{{{ a }}}}</p>\n</template>\n<script{attributes}>\n{script}\n</script>\n");
    let view = script_view(&component).expect("a script block");
    if view.typescript {
        TypeScriptFrontend::shape_text(&view.text, false)
    } else {
        JavaScriptFrontend::shape_text(&view.text)
    }
}

fn typescript(script: &str) -> Result<SyntaxNode, (usize, usize)> {
    shape(script, " setup lang=\"ts\"")
}

fn javascript(script: &str) -> Result<SyntaxNode, (usize, usize)> {
    shape(script, "")
}

#[test]
fn a_repair_in_a_typescript_vue_script_changes_only_its_own_form() {
    TYPESCRIPT.assert_pairs(&typescript);
}

#[test]
fn a_repair_in_a_javascript_vue_script_changes_only_its_own_form() {
    JAVASCRIPT.assert_pairs(&javascript);
}

#[test]
fn every_vue_script_form_together_reads_as_each_alone() {
    TYPESCRIPT.assert_together(&typescript);
    JAVASCRIPT.assert_together(&javascript);
}
