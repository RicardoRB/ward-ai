use std::ops::Deref;

fn takes(text: &str) -> usize {
    text.len()
}

fn takes_slice(items: &[u8]) -> usize {
    items.len()
}

fn takes_mut(items: &mut [u8]) {
    items.reverse();
}

struct Wrapper(String);

impl Deref for Wrapper {
    type Target = str;

    fn deref(&self) -> &str {
        &self.0
    }
}

struct Counter;

impl Counter {
    fn count(&self, text: &str) -> usize {
        text.len()
    }
}

pub fn run(owned: String, list: Vec<u8>, boxed: Box<String>, mut buffer: Vec<u8>, wrapper: Wrapper, counter: Counter) -> usize {
    takes_mut(&mut *buffer);
    takes(&*owned) + takes_slice(&*list) + takes(&**boxed) + takes(&*wrapper) + counter.count(&*owned)
}
