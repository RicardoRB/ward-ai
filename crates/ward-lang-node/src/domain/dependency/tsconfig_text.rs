//! The effective `baseUrl` and `paths` of each `tsconfig.json` of a run, read from the texts of the
//! project's config files, as 0.12.x's `NodeTsConfigText` reads them: comments and trailing commas
//! are dropped, and a relative `extends` that names a config of the run is merged, its own values
//! losing to the extending config's. An `extends` of a package config is not followed.

use super::layout::NodeTsConfig;
use crate::domain::project::manifest::{NodeManifest, Value};
use crate::domain::project::paths::{join, parent};
pub use crate::domain::project::jsonc::parse;
use std::collections::BTreeMap;

const TSCONFIG: &str = "tsconfig.json";
const JSON_SUFFIX: &str = ".json";
const MAX_EXTENDS_DEPTH: usize = 10;

#[derive(Default)]
struct Effective {
    base_url: Option<String>,
    paths_base: Option<String>,
    paths: Vec<(String, Vec<String>)>,
}

/// The configs of the `tsconfig.json` files among `texts`, keyed by project-relative path.
#[must_use]
pub fn read(texts: &BTreeMap<String, String>) -> Vec<NodeTsConfig> {
    texts
        .keys()
        .filter(|path| *path == TSCONFIG || path.ends_with(&format!("/{TSCONFIG}")))
        .map(|path| {
            let effective = load(texts, path, 0);
            NodeTsConfig {
                directory: parent(path).to_owned(),
                base_url: effective.base_url,
                paths_base: effective.paths_base,
                paths: effective.paths,
                ..NodeTsConfig::default()
            }
        })
        .collect()
}

fn load(texts: &BTreeMap<String, String>, path: &str, depth: usize) -> Effective {
    let Some(json) = texts.get(path).and_then(|text| parse(text)) else {
        return Effective::default();
    };
    let directory = parent(path);
    let inherited = inherited(texts, directory, &json, depth);
    let options = match json.member("compilerOptions").map(|member| &member.value) {
        Some(Value::Object(members)) => members.as_slice(),
        _ => &[],
    };
    let option = |key: &str| options.iter().find(|member| member.key == key).map(|member| &member.value);
    let base_url = match option("baseUrl") {
        Some(Value::Text(text)) => join(directory, text),
        _ => None,
    }
    .or(inherited.base_url);
    let Some(Value::Object(declared)) = option("paths") else {
        return Effective {
            base_url,
            paths_base: inherited.paths_base,
            paths: inherited.paths,
        };
    };
    Effective {
        paths_base: Some(base_url.clone().unwrap_or_else(|| directory.to_owned())),
        base_url,
        paths: declared
            .iter()
            .filter_map(|member| match &member.value {
                Value::Array(items) => Some((
                    member.key.clone(),
                    items
                        .iter()
                        .filter_map(|item| match item {
                            Value::Text(text) => Some(text.clone()),
                            _ => None,
                        })
                        .collect(),
                )),
                _ => None,
            })
            .collect(),
    }
}

fn inherited(texts: &BTreeMap<String, String>, directory: &str, json: &NodeManifest, depth: usize) -> Effective {
    let Some(name) = json.text("extends").filter(|_| depth < MAX_EXTENDS_DEPTH) else {
        return Effective::default();
    };
    if !name.starts_with("./") && !name.starts_with("../") {
        return Effective::default();
    }
    let file = if name.ends_with(JSON_SUFFIX) {
        name.to_owned()
    } else {
        format!("{name}{JSON_SUFFIX}")
    };
    // An extends that names no file of the run is skipped.
    join(directory, &file)
        .filter(|base| texts.contains_key(base))
        .map_or_else(Effective::default, |base| load(texts, &base, depth + 1))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn texts(entries: &[(&str, &str)]) -> BTreeMap<String, String> {
        entries.iter().map(|(path, text)| ((*path).to_owned(), (*text).to_owned())).collect()
    }

    #[test]
    fn paths_and_base_url_merge_through_a_relative_extends_with_comments() {
        let configs = read(&texts(&[
            ("tsconfig.base.json", "{ /* base */ \"compilerOptions\": { \"baseUrl\": \"src\", \"paths\": { \"@/*\": [\"lib/*\",], }, }, }"),
            ("app/tsconfig.json", "{\n  // app\n  \"extends\": \"../tsconfig.base\"\n}"),
            ("tsconfig.json", "{ \"compilerOptions\": { \"paths\": { \"~/*\": [\"./x/*\", 1] } } }"),
        ]));
        assert_eq!(configs.len(), 2);
        assert_eq!(configs[0].directory, "app");
        assert_eq!(configs[0].base_url.as_deref(), Some("src"));
        assert_eq!(configs[0].paths_base.as_deref(), Some("src"));
        assert_eq!(configs[0].paths, vec![("@/*".to_owned(), vec!["lib/*".to_owned()])]);
        assert_eq!(configs[1].directory, "");
        assert_eq!(configs[1].base_url, None);
        assert_eq!(configs[1].paths_base.as_deref(), Some(""));
        assert_eq!(configs[1].paths, vec![("~/*".to_owned(), vec!["./x/*".to_owned()])]);
    }

    #[test]
    fn a_package_extends_is_not_followed() {
        let configs = read(&texts(&[("tsconfig.json", "{ \"extends\": \"@tsconfig/node20\" }")]));
        assert_eq!(configs[0].paths_base, None);
    }
}
