pub fn of_str(s: &str) -> usize {
    s.bytes().count()
}

pub fn of_string(s: String) -> usize {
    s.bytes().count()
}

pub fn of_owned_literal() -> usize {
    let text = String::from("hello");
    text.bytes().count()
}

pub struct Name {
    value: String,
}

impl Name {
    pub fn size(&self) -> usize {
        self.value.bytes().count()
    }
}
