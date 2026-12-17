fn inner(wrapped: &Box<String>) -> &str {
    let text = "wrapped.deref()";
    // wrapped.deref()
    let _ = text;
    wrapped.as_str()
}
