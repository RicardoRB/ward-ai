//! The check of React Native components that exist on one platform only.

use ward_analysis_api::domain::ir::{SourceUnit, Span, SyntaxNode};
use ward_analysis_engine::domain::check::{leaf_text, leaves, text, visits};

const MODULE: &str = "react-native";
const SOURCE_SUFFIXES: [&str; 4] = ["js", "jsx", "ts", "tsx"];

/// Whether the file is named for the platform: `Name.<platform>.<js|jsx|ts|tsx>`.
fn is_platform_file(path: &str, platform: &str) -> bool {
    SOURCE_SUFFIXES.iter().any(|suffix| path.ends_with(&format!(".{platform}.{suffix}")))
}

/// A component of `react-native` named for one platform (`...Android`, `...IOS`) that is imported
/// in a file that does not carry that platform in its name.
#[must_use]
pub fn platform_components(root: &SyntaxNode, unit: &SourceUnit) -> Vec<Span> {
    let path = unit.path().replace('\\', "/");
    visits(root, &|kind| kind == "importFrom")
        .into_iter()
        .filter(|visit| leaves(visit.node).iter().any(|token| leaf_text(token).trim_matches(['\'', '"']) == MODULE))
        .filter_map(|visit| visit.parent())
        .flat_map(|block| {
            block
                .children
                .iter()
                .filter(|part| part.kind == "importModuleItems")
                .flat_map(|items| items.children.iter().filter(|item| item.kind == "importAliasName"))
                .filter_map(|item| {
                    let name = text(item.children.first()?);
                    let platform = if name.len() > "Android".len() && name.ends_with("Android") {
                        "android"
                    } else if name.len() > "IOS".len() && name.ends_with("IOS") {
                        "ios"
                    } else {
                        return None;
                    };
                    (!is_platform_file(&path, platform)).then_some(item.span)
                })
                .collect::<Vec<_>>()
        })
        .collect()
}
