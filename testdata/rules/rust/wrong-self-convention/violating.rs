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
