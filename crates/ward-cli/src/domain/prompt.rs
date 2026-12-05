//! What an agent prompt carries and where a secret rule matched in it. A finding never holds the
//! secret.

/// The typed message, which has no path, and the files it attaches, by the path the agent gave.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PromptInput {
    pub message: String,
    pub files: Vec<String>,
}

impl PromptInput {
    /// A prompt with a message and no attached file.
    pub fn message(message: &str) -> PromptInput {
        PromptInput { message: message.to_owned(), files: Vec::new() }
    }
}

/// Where a rule matched: `file` is `None` for the message; `line` and `column` are 1-based.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PromptFinding {
    pub file: Option<String>,
    pub rule_id: String,
    pub line: u32,
    pub column: u32,
}
