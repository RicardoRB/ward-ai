//! Collects the problems of a rule configuration, each naming the file, the table and the key.

/// The problems found so far, each as `file: table key: detail`.
#[derive(Debug, Clone)]
pub(super) struct Problems {
    file: String,
    messages: Vec<String>,
}

impl Problems {
    pub(super) fn new(file: &str, existing: &[String]) -> Self {
        Self {
            file: file.to_owned(),
            messages: existing.to_vec(),
        }
    }

    /// Adds `file: table key: detail`; `table` or `key` may be empty.
    pub(super) fn add(&mut self, table: &str, key: &str, detail: &str) {
        let where_ = format!(
            "{}{}",
            if table.is_empty() {
                String::new()
            } else {
                format!(" {table}")
            },
            if key.is_empty() {
                String::new()
            } else {
                format!(" {key}")
            }
        );
        let separator = if where_.is_empty() { " " } else { ": " };
        self.messages
            .push(format!("{}:{where_}{separator}{detail}", self.file));
    }

    pub(super) fn messages(&self) -> &[String] {
        &self.messages
    }

    pub(super) fn is_empty(&self) -> bool {
        self.messages.is_empty()
    }
}

/// A list as Java prints it: `[a, b]`.
pub(super) fn list<S: AsRef<str>>(items: &[S]) -> String {
    let inner: Vec<&str> = items.iter().map(AsRef::as_ref).collect();
    format!("[{}]", inner.join(", "))
}
