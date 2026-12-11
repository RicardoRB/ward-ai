pub fn grab(o: &Option<String>) -> Option<&String> {
    o.as_ref().take()
}
