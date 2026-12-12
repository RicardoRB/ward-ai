use std::fmt;

struct Tag(String);

impl Tag {
    fn fmt(&self) -> String {
        self.0.clone()
    }
}
impl fmt::Display for Tag {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0)
    }
}
