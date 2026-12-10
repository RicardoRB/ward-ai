//! The tree `@stoplight/better-ajv-errors` builds from ajv errors: one level for each chunk of the
//! instance path, the errors of a value at its node. It drops the redundant errors and merges the
//! `enum` errors of a value.
use super::error::SchemaError;
use super::json_values;
use crate::domain::document::DocNode;

#[derive(Default)]
struct ErrorTree {
    children: Vec<(String, ErrorTree)>,
    errors: Vec<SchemaError>,
}

/// Builds the tree of `errors`, filtered, and lists its errors in tree order.
pub(super) fn flatten(errors: &[SchemaError]) -> Vec<SchemaError> {
    let mut root = ErrorTree::default();
    for error in errors {
        root.attach(error);
    }
    root.drop_combinator_errors();
    root.filter_children();
    let mut flat = Vec::new();
    root.collect(&mut flat);
    flat
}

impl ErrorTree {
    fn attach(&mut self, error: &SchemaError) {
        let chunks = chunks(&error.instance_path);
        let mut node = self;
        for chunk in chunks {
            node = node.child(chunk);
        }
        node.errors.push(error.clone());
    }

    fn child(&mut self, chunk: String) -> &mut ErrorTree {
        let index = match self.children.iter().position(|(key, _)| *key == chunk) {
            Some(index) => index,
            None => {
                self.children.push((chunk, ErrorTree::default()));
                self.children.len() - 1
            }
        };
        &mut self.children[index].1
    }

    fn drop_combinator_errors(&mut self) {
        if self.errors.iter().any(|error| error.keyword == "anyOf") && !self.children.is_empty() {
            self.errors.clear();
        }
    }

    /// Filters every child; an all-`enum` child is removed while it has siblings.
    fn filter_children(&mut self) {
        let mut index = 0;
        while index < self.children.len() {
            let siblings = self.children.len();
            let child = &mut self.children[index].1;
            child.drop_combinator_errors();
            if all_enum(&child.errors) && siblings > 1 {
                self.children.remove(index);
                continue;
            }
            child.filter_children();
            index += 1;
        }
    }

    fn collect(&self, out: &mut Vec<SchemaError>) {
        if all_enum(&self.errors) {
            out.push(merged(&self.errors));
        } else {
            out.extend(self.errors.iter().cloned());
        }
        for (_, child) in &self.children {
            child.collect(out);
        }
    }
}

fn all_enum(errors: &[SchemaError]) -> bool {
    !errors.is_empty() && errors.iter().all(|error| error.keyword == "enum")
}

/// One `enum` error with the distinct allowed values of all of them.
fn merged(errors: &[SchemaError]) -> SchemaError {
    let mut allowed: Vec<DocNode> = Vec::new();
    for value in errors.iter().flat_map(|error| &error.allowed) {
        if !allowed.iter().any(|known| json_values::equal(known, value)) {
            allowed.push(value.clone());
        }
    }
    SchemaError {
        allowed,
        ..SchemaError::of("enum", &errors[0].instance_path, errors[0].message.clone())
    }
}

/// The chunks of an instance path, each `/name` or `/name/index`; the root has one empty chunk.
fn chunks(path: &str) -> Vec<String> {
    if path.is_empty() {
        return vec![String::new()];
    }
    let bytes = path.as_bytes();
    let mut chunks = Vec::new();
    let mut at = 0;
    while at < bytes.len() {
        match chunk_end(bytes, at) {
            Some(end) => {
                chunks.push(path[at..end].to_owned());
                at = end;
            }
            None => at += 1,
        }
    }
    chunks
}

/// The end of the chunk that starts at `at`, which matches `/[\w$_-]+(/\d+)?`.
fn chunk_end(bytes: &[u8], at: usize) -> Option<usize> {
    if bytes[at] != b'/' {
        return None;
    }
    let name = run(bytes, at + 1, |byte| {
        byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'$' | b'-')
    });
    if name == at + 1 {
        return None;
    }
    if bytes.get(name) == Some(&b'/') {
        let digits = run(bytes, name + 1, |byte| byte.is_ascii_digit());
        if digits > name + 1 {
            return Some(digits);
        }
    }
    Some(name)
}

fn run(bytes: &[u8], from: usize, accepts: impl Fn(u8) -> bool) -> usize {
    let mut end = from;
    while end < bytes.len() && accepts(bytes[end]) {
        end += 1;
    }
    end
}
