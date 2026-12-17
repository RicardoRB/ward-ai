trait Label {
    fn label(&self) -> &str;
}
struct Named {
    text: String,
}
impl Label for Named {
    fn label(&self) -> &str {
        "named"
    }
}
impl Named {
    fn name(&self) -> &str {
        &self.text
    }
    fn fixed(&self) -> &'static str {
        "fixed"
    }
    fn note(&self) -> &str {
        // "named"
        let note = "named";
        note
    }
}
