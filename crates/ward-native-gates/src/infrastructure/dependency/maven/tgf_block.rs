//! One module's block of the verbose TGF log, and the node of a line.

use crate::infrastructure::patterns::compiled;
use regex::Regex;
use std::collections::HashMap;
use std::sync::OnceLock;

const INFO: &str = "[INFO] ";
const MIN_COORDINATE_PARTS: usize = 5;
const REASON_SEPARATOR: &str = " - ";

fn header() -> Option<&'static Regex> {
    static PATTERN: OnceLock<Option<Regex>> = OnceLock::new();
    compiled(&PATTERN, r"^-+\s+\S+:tree\s+\([^)]*\)\s+@\s+(\S+)\s+-+$")
}

fn node_line() -> Option<&'static Regex> {
    static PATTERN: OnceLock<Option<Regex>> = OnceLock::new();
    compiled(&PATTERN, r"^(-?\d+) (\S.*:.*)$")
}

fn edge_line() -> Option<&'static Regex> {
    static PATTERN: OnceLock<Option<Regex>> = OnceLock::new();
    compiled(&PATTERN, r"^(-?\d+) (-?\d+) (\S+)$")
}

fn managed() -> Option<&'static Regex> {
    static PATTERN: OnceLock<Option<Regex>> = OnceLock::new();
    compiled(&PATTERN, r"version managed from ([^;)\s]+)")
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TgfNode {
    pub name: String,
    pub version: String,
    pub scope: String,
    pub omitted: bool,
    pub cycle: bool,
    pub premanaged: String,
}

impl TgfNode {
    /// `group:artifact:type[:classifier]:version[:scope]`, in parentheses when Maven omitted it.
    pub fn parse(text: &str) -> TgfNode {
        let omitted = text.starts_with('(');
        let reason_at = text.find(REASON_SEPARATOR).unwrap_or(text.len());
        let body = if omitted { &text[1..reason_at.max(1)] } else { text };
        let reason = if omitted { &text[reason_at..] } else { "" };
        let parts: Vec<&str> = body.split(':').collect();
        let has_scope = parts.len() >= MIN_COORDINATE_PARTS;
        TgfNode {
            name: format!("{}:{}", parts[0], parts.get(1).copied().unwrap_or("")),
            version: parts[parts.len() - if has_scope { 2 } else { 1 }].to_owned(),
            scope: if has_scope { parts[parts.len() - 1].to_owned() } else { String::new() },
            omitted,
            cycle: reason.contains("cycle"),
            premanaged: managed().and_then(|pattern| pattern.captures(text)).map(|found| found[1].to_owned()).unwrap_or_default(),
        }
    }
}

#[derive(Debug)]
pub struct TgfBlock {
    pub artifact_id: String,
    /// Node keys in log order.
    pub order: Vec<String>,
    pub nodes: HashMap<String, TgfNode>,
    parents: HashMap<String, String>,
    pub root: String,
    edges_started: bool,
}

impl TgfBlock {
    fn new(artifact_id: &str) -> TgfBlock {
        TgfBlock {
            artifact_id: artifact_id.to_owned(),
            order: Vec::new(),
            nodes: HashMap::new(),
            parents: HashMap::new(),
            root: String::new(),
            edges_started: false,
        }
    }

    /// The blocks of a reactor log, one per module, from its `[INFO]` lines.
    pub fn parse(output: &str) -> Vec<TgfBlock> {
        let mut blocks: Vec<TgfBlock> = Vec::new();
        for raw in output.lines().filter(|line| line.starts_with(INFO)) {
            let line = raw[INFO.len()..].trim();
            if let Some(found) = header().and_then(|pattern| pattern.captures(line)) {
                blocks.push(TgfBlock::new(&found[1]));
            } else if let Some(block) = blocks.last_mut() {
                block.add(line);
            }
        }
        blocks
    }

    fn add(&mut self, line: &str) {
        if line == "#" {
            self.edges_started = true;
        } else if self.edges_started {
            if let Some(edge) = edge_line().and_then(|pattern| pattern.captures(line)) {
                self.parents.insert(edge[2].to_owned(), edge[1].to_owned());
            }
        } else if let Some(node) = node_line().and_then(|pattern| pattern.captures(line)) {
            let key = node[1].to_owned();
            if self.root.is_empty() {
                self.root = key.clone();
            }
            if self.nodes.insert(key.clone(), TgfNode::parse(&node[2])).is_none() {
                self.order.push(key);
            }
        }
    }

    pub fn parent(&self, key: &str) -> &str {
        self.parents.get(key).map_or(self.root.as_str(), String::as_str)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_coordinates_omitted_nodes_cycles_and_managed_versions() {
        let plain = TgfNode::parse("org.a:b:jar:1.0:compile");
        assert_eq!((plain.name.as_str(), plain.version.as_str(), plain.scope.as_str(), plain.omitted), ("org.a:b", "1.0", "compile", false));
        let classified = TgfNode::parse("org.a:b:jar:tests:1.0:test");
        assert_eq!((classified.version.as_str(), classified.scope.as_str()), ("1.0", "test"));
        let bare = TgfNode::parse("org.a:b:pom:2.0");
        assert_eq!((bare.version.as_str(), bare.scope.as_str()), ("2.0", ""));
        let omitted = TgfNode::parse("(org.a:b:jar:1.1:compile - omitted for duplicate)");
        assert!(omitted.omitted && !omitted.cycle);
        let cycle = TgfNode::parse("(org.a:b:jar:1.1:compile - omitted for cycle)");
        assert!(cycle.cycle);
        let managed = TgfNode::parse("(org.a:b:jar:2.0:compile - version managed from 1.0; omitted for duplicate)");
        assert_eq!(managed.premanaged, "1.0");
    }

    #[test]
    fn splits_a_reactor_log_into_blocks_with_parents() {
        let log = "[INFO] --- dependency:3.11.0:tree (default-cli) @ app ---\n[INFO] 1 g:app:jar:1 \n[INFO] 2 org.a:b:jar:1.0:compile\n[INFO] 3 org.a:c:jar:1.0:compile\n[INFO] #\n[INFO] 1 2 compile\n[INFO] 2 3 compile\nnoise\n";
        let blocks = TgfBlock::parse(log);
        assert_eq!(blocks.len(), 1);
        let block = &blocks[0];
        assert_eq!((block.artifact_id.as_str(), block.root.as_str(), block.order.len()), ("app", "1", 3));
        assert_eq!((block.parent("2"), block.parent("3"), block.parent("9")), ("1", "2", "1"));
    }
}
