use std::pin::Pin;

fn boxed(text: &str) -> Option<char> {
    let mut it = Box::new(text.chars().peekable());
    it.as_mut().peek().copied()
}

fn pinned(text: &str) -> Option<char> {
    let mut it = Box::pin(text.chars().peekable());
    it.as_mut().peek().copied()
}

fn through_deref(text: &str) -> Option<char> {
    let mut it = Box::new(text.chars().peekable());
    let inner = &mut *it;
    inner.peek().copied()
}

fn unresolved(stream: source::Stream) {
    let mut it = Box::pin(stream.peekable());
    it.as_mut().peek();
}

fn pin_type(it: Pin<&mut std::iter::Peekable<std::str::Chars<'_>>>) -> Option<char> {
    it.peek().copied()
}
