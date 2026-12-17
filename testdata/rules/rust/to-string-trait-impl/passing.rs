use std::fmt;

struct Name(String);

impl fmt::Display for Name {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

fn text() -> &'static str {
    "impl ToString for Name {}"
}
// impl ToString for Name {}
