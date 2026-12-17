struct Name(String);

impl ToString for Name {
    fn to_string(&self) -> String {
        self.0.clone()
    }
}
