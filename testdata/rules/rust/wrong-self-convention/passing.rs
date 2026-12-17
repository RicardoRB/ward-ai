struct Name(String);

impl Name {
    fn from_text(other: &str) -> Name {
        Name(other.to_owned())
    }

    fn into_text(self) -> String {
        self.0
    }

    fn as_text(&self) -> &str {
        &self.0
    }

    fn to_text(&self) -> String {
        self.0.clone()
    }

    fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    fn plain(self) -> String {
        self.0
    }
}

trait Convert {
    fn into_text(&self) -> String;
}

impl Convert for Name {
    fn into_text(&self) -> String {
        self.0.clone()
    }
}

fn text() -> &'static str {
    // fn as_text(self) -> String
    "fn as_text(self) -> String"
}
