use std::fmt;

struct Tag(String);
struct Label(String);

impl Tag {
    fn text(&self) -> String {
        self.0.clone()
    }
}
impl Label {
    fn fmt(&self) -> String {
        self.0.clone()
    }
}
impl fmt::Display for Tag {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0)
    }
}

// fn fmt(&self) in a comment
const NOTE: &str = "fn fmt(&self)";
