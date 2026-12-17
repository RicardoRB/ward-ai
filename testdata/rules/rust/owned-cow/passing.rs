use std::borrow::Cow;

fn name(text: Cow<'_, str>) -> usize {
    text.len()
}

fn data() -> Cow<'static, [u8]> {
    Cow::Owned(Vec::new())
}

fn text() -> &'static str {
    "Cow<'_, String>"
}
// Cow<'_, String>
