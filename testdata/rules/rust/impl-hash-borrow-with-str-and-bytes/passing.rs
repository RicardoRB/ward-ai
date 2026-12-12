use std::borrow::Borrow;

struct Name(String);
struct Other(String);

impl Borrow<str> for Name {
    fn borrow(&self) -> &str {
        &self.0
    }
}
impl Borrow<[u8]> for Other {
    fn borrow(&self) -> &[u8] {
        self.0.as_bytes()
    }
}

// impl Borrow<str> for Name and impl Borrow<[u8]> for Name in a comment
const NOTE: &str = "impl Borrow<[u8]> for Name";
