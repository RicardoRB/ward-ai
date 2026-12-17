use std::ops::Deref;

fn inner(wrapped: &Box<String>) -> &str {
    wrapped.deref().as_str()
}
