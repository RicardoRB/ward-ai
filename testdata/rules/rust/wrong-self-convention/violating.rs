struct Name(String);

impl Name {
    fn from_text(&self, other: &str) -> Name {
        Name(other.to_owned())
    }

    fn into_text(&self) -> String {
        self.0.clone()
    }

    fn as_text(self) -> String {
        self.0
    }

    fn to_text(self) -> String {
        self.0
    }
}

struct Owned(String);

impl Owned {
    fn is_blank(self) -> bool {
        self.0.is_empty()
    }
}

mod nested {
    pub struct Buffer(Vec<u8>);
}

impl nested::Buffer {
    fn to_bytes(self) -> Vec<u8> {
        self.0
    }
}
