struct Name(String);

impl Name {
    fn to_string(&self) -> String {
        self.0.clone()
    }
}
