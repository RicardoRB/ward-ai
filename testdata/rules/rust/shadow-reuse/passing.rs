pub fn trimmed(text: &str) -> usize {
    let clean = text.trim();
    clean.len()
}

pub struct Named {
    pub name: String,
}

impl Named {
    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn shown(&self) -> usize {
        let name = self.name();
        name.len()
    }
}

pub fn text() -> &'static str {
    // let text = text.trim();
    "let text = text.trim();"
}
