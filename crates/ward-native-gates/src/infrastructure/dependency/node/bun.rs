//! `bun.lock`, the text lockfile of Bun (JSON with comments and trailing commas), versions 0, 1 and 2.

use super::lock::{npm_id, Collector, NodeLock};
use crate::domain::dependency::PackageId;
use serde_json::{Map, Value};
use std::collections::{BTreeSet, HashMap};

const EDGES: [&str; 3] = ["dependencies", "optionalDependencies", "peerDependencies"];
const NON_RELEASE: [&str; 7] = ["workspace:", "github:", "git+", "file:", "link:", "http", "git:"];

/// Removes comments and trailing commas so that the text is JSON.
fn to_json(text: &str) -> String {
    let chars: Vec<char> = text.chars().collect();
    let mut out = String::with_capacity(text.len());
    let mut index = 0;
    while index < chars.len() {
        index = step(&chars, index, &mut out);
    }
    out
}

fn starts_with(chars: &[char], index: usize, text: &str) -> bool {
    text.chars().enumerate().all(|(offset, expected)| chars.get(index + offset) == Some(&expected))
}

fn step(chars: &[char], index: usize, out: &mut String) -> usize {
    let current = chars[index];
    if current == '"' {
        return copy_string(chars, index, out);
    }
    if starts_with(chars, index, "//") {
        return chars[index..].iter().position(|c| *c == '\n').map_or(chars.len(), |end| index + end);
    }
    if starts_with(chars, index, "/*") {
        let end = (index + 2..chars.len()).find(|at| starts_with(chars, *at, "*/"));
        return end.map_or(chars.len(), |at| at + 2);
    }
    if current == '}' || current == ']' {
        trim_trailing_comma(out);
    }
    out.push(current);
    index + 1
}

fn copy_string(chars: &[char], start: usize, out: &mut String) -> usize {
    out.push('"');
    let mut index = start + 1;
    while index < chars.len() {
        let current = chars[index];
        out.push(current);
        index += 1;
        if current == '\\' && index < chars.len() {
            out.push(chars[index]);
            index += 1;
        } else if current == '"' {
            break;
        }
    }
    index
}

fn trim_trailing_comma(out: &mut String) {
    let kept = out.trim_end().len();
    if out[..kept].ends_with(',') {
        out.remove(kept - 1);
    }
}

type Tuple = Vec<Value>;

struct Bun {
    packages: Vec<(String, Tuple)>,
    index: HashMap<String, usize>,
    workspace_names: HashMap<String, String>,
}

pub fn read(text: &str) -> Result<NodeLock, String> {
    let parsed: Value = serde_json::from_str(&to_json(text)).map_err(|_| "it is not valid JSON".to_owned())?;
    let root = parsed.as_object().ok_or("it is not a JSON object")?;
    match root.get("lockfileVersion").and_then(Value::as_i64) {
        Some(0..=2) => {}
        _ => return Err(format!("unsupported lockfileVersion {}", root.get("lockfileVersion").map_or_else(|| "null".to_owned(), ToString::to_string))),
    }
    Ok(Bun::new(root).into_lock())
}

impl Bun {
    fn new(root: &Map<String, Value>) -> Bun {
        let packages: Vec<(String, Tuple)> = root
            .get("packages")
            .and_then(Value::as_object)
            .into_iter()
            .flatten()
            .filter_map(|(key, value)| value.as_array().filter(|tuple| !tuple.is_empty()).map(|tuple| (key.clone(), tuple.clone())))
            .collect();
        let index = packages.iter().enumerate().map(|(position, (key, _))| (key.clone(), position)).collect();
        let workspace_names = root
            .get("workspaces")
            .and_then(Value::as_object)
            .into_iter()
            .flatten()
            .map(|(path, body)| (path.clone(), body.get("name").and_then(Value::as_str).unwrap_or("").to_owned()))
            .collect();
        Bun { packages, index, workspace_names }
    }

    fn into_lock(self) -> NodeLock {
        let mut collector = Collector::default();
        for (key, tuple) in &self.packages {
            if let Some(id) = id_of(tuple) {
                let required: BTreeSet<PackageId> = required_names(tuple).iter().filter_map(|name| self.resolve_key(key, name).and_then(|found| self.id_at(&found))).collect();
                collector.add(id, released(tuple), required);
            }
        }
        let packages = collector.packages();
        NodeLock { packages, directs: Box::new(move |member, name, _| self.resolve_key(self.workspace_names.get(member).map_or("", String::as_str), name).and_then(|found| self.id_at(&found))) }
    }

    fn id_at(&self, key: &str) -> Option<PackageId> {
        id_of(&self.packages[*self.index.get(key)?].1)
    }

    /// The key of `name` as seen from `from`: nested under each ancestor package, then at the top.
    fn resolve_key(&self, from: &str, name: &str) -> Option<String> {
        let mut parents = segments(from);
        loop {
            let key = if parents.is_empty() { name.to_owned() } else { format!("{}/{name}", parents.join("/")) };
            if self.index.contains_key(&key) {
                return Some(key);
            }
            parents.pop()?;
        }
    }
}

fn spec(tuple: &[Value]) -> &str {
    tuple.first().and_then(Value::as_str).unwrap_or("")
}

fn id_of(tuple: &[Value]) -> Option<PackageId> {
    let spec = spec(tuple);
    let at = spec.get(1..).and_then(|rest| rest.find('@'))? + 1;
    let version = &spec[at + 1..];
    (!version.starts_with("workspace:")).then(|| npm_id(&spec[..at], version))
}

fn released(tuple: &[Value]) -> bool {
    let spec = spec(tuple);
    let version = spec.get(1..).and_then(|rest| rest.find('@')).map_or(spec, |at| &spec[at + 2..]);
    NON_RELEASE.iter().all(|prefix| !version.starts_with(prefix))
}

fn required_names(tuple: &[Value]) -> Vec<String> {
    tuple.iter().filter_map(Value::as_object).flat_map(|info| EDGES.iter().filter_map(|section| info.get(*section).and_then(Value::as_object))).flat_map(|deps| deps.keys().cloned()).collect()
}

/// `a/@s/b/c` is the packages `a`, `@s/b` and `c`.
fn segments(key: &str) -> Vec<String> {
    let parts: Vec<&str> = if key.is_empty() { Vec::new() } else { key.split('/').collect() };
    let mut result = Vec::new();
    let mut index = 0;
    while index < parts.len() {
        let scoped = parts[index].starts_with('@') && index + 1 < parts.len();
        result.push(if scoped { format!("{}/{}", parts[index], parts[index + 1]) } else { parts[index].to_owned() });
        index += if scoped { 2 } else { 1 };
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    const LOCK: &str = r#"{
  // comment
  "lockfileVersion": 1, /* block */
  "workspaces": {
    "": { "name": "root", "dependencies": { "a": "^1" }, },
    "packages/w": { "name": "w" },
  },
  "packages": {
    "a": ["a@1.0.0", "", { "dependencies": { "b": "^2", "@s/c": "1" } }, "sha"],
    "b": ["b@2.0.0", "", {}, "sha"],
    "a/b": ["b@2.1.0", "", {}, "sha"],
    "@s/c": ["@s/c@git+https://x/c.git#abc", "", {}],
    "root": ["root@workspace:.", "", {}],
    "empty": [],
    "skip": "text",
  }
}"#;

    #[test]
    fn packages_requirements_and_release_flags_are_read() {
        let lock = read(LOCK).unwrap();
        let a = npm_id("a", "1.0.0");
        assert_eq!(lock.packages[&a].requires, BTreeSet::from([npm_id("b", "2.1.0"), npm_id("@s/c", "git+https://x/c.git#abc")]));
        assert!(lock.packages[&a].released && !lock.packages[&npm_id("@s/c", "git+https://x/c.git#abc")].released);
        assert!(!lock.packages.keys().any(|id| id.name == "root"));
        assert_eq!((lock.directs)("", "a", ""), Some(a));
        assert_eq!((lock.directs)("packages/w", "b", ""), Some(npm_id("b", "2.0.0")));
        assert_eq!((lock.directs)("", "nobody", ""), None);
    }

    #[test]
    fn segments_keep_scopes_together() {
        assert_eq!(segments("a/@s/b/c"), ["a", "@s/b", "c"]);
        assert_eq!(segments("@s"), ["@s"]);
        assert!(segments("").is_empty());
    }

    #[test]
    fn comments_and_trailing_commas_go_but_strings_stay() {
        assert_eq!(to_json("{\"a\": \"x // y, /* z */\\\"\", // c\n \"b\": [1, 2,\n],}"), "{\"a\": \"x // y, /* z */\\\"\", \n \"b\": [1, 2\n]}");
        assert_eq!(to_json("/* open"), "");
        assert_eq!(to_json("// only"), "");
    }

    #[test]
    fn a_broken_lockfile_names_the_problem() {
        assert_eq!(read("{").err().unwrap(), "it is not valid JSON");
        assert_eq!(read("[]").err().unwrap(), "it is not a JSON object");
        assert_eq!(read("{}").err().unwrap(), "unsupported lockfileVersion null");
        assert_eq!(read("{\"lockfileVersion\": 3}").err().unwrap(), "unsupported lockfileVersion 3");
    }
}
