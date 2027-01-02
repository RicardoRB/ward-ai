//! A call of a record component's accessor inside a compact constructor, where the component
//! parameter itself is in scope and the accessor would read the not yet assigned field.
use crate::domain::checks::finder_checks::{FindBoxed, Hit, all_descendants};
use ward_analysis_engine::domain::check::{text, visits};
use ward_analysis_engine::domain::regex::JavaRegex;

/// The finder of the `compact-constructor-accessor` check.
pub fn compact_constructor_accessor() -> FindBoxed {
    Box::new(|root, _| {
        let mut hits = Vec::new();
        for record in visits(root, &|kind| kind == "recordDeclaration") {
            let components: Vec<String> = record
                .node
                .children
                .iter()
                .filter(|header| header.kind == "recordHeader")
                .flat_map(|header| all_descendants(header))
                .filter(|node| node.kind == "recordComponent")
                .filter_map(|component| {
                    component.children.iter().rfind(|c| c.kind == "identifier").map(text)
                })
                .filter(|name| !name.is_empty())
                .collect();
            if components.is_empty() {
                continue;
            }
            let names = components.join("|");
            let Ok(accessor) = JavaRegex::new(&format!("^(?:this\\.)?(?:{names})\\(\\)$")) else {
                continue;
            };
            for compact in record
                .node
                .children
                .iter()
                .filter(|body| body.kind == "recordBody")
                .flat_map(|body| body.children.iter())
                .filter(|member| member.kind == "compactConstructorDeclaration")
            {
                hits.extend(
                    all_descendants(compact)
                        .into_iter()
                        .filter(|node| node.kind == "expression")
                        .filter(|node| accessor.is_whole_match(&text(node)))
                        .map(|node| Hit::at(node.span)),
                );
            }
        }
        hits
    })
}
