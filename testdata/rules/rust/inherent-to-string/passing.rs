use std::fmt;

struct Name(String);

impl Name {
    fn to_text(&self) -> String {
        self.0.clone()
    }

    fn to_string_with(&self, suffix: &str) -> String {
        format!("{}{}", self.0, suffix)
    }
}

fn text() -> &'static str {
    "fn to_string(&self) -> String {}"
}
// fn to_string(&self) -> String {}
