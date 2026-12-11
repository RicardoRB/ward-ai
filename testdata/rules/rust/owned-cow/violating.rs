use std::borrow::Cow;

fn name(text: Cow<'_, String>) -> usize {
    text.len()
}

fn data() -> Cow<'static, Vec<u8>> {
    Cow::Owned(Vec::new())
}
