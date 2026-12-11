pub fn grab(o: &mut Option<String>) -> Option<String> {
    o.take()
}

pub fn view(o: &Option<String>) -> Option<&String> {
    o.as_ref()
}

// o.as_ref().take()
pub fn described() -> &'static str {
    "o.as_ref().take()"
}
