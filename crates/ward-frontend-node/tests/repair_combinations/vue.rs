//! The script of a Vue component, read through its script view.

use crate::typescript::{javascript_forms, javascript_repaired, typescript_forms, typescript_repaired};
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_frontend_node::infrastructure::typescript::{JavaScriptFrontend, TypeScriptFrontend};
use ward_frontend_node::infrastructure::vue::script_view;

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
    typescript_forms(&typescript_repaired(false)).assert_pairs(&typescript);
}

#[test]
fn a_repair_in_a_javascript_vue_script_changes_only_its_own_form() {
    javascript_forms(&javascript_repaired()).assert_pairs(&javascript);
}

#[test]
fn every_vue_script_form_together_reads_as_each_alone() {
    typescript_forms(&typescript_repaired(false)).assert_together(&typescript);
    javascript_forms(&javascript_repaired()).assert_together(&javascript);
}
