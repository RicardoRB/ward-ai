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

pub fn annotated(owned: String, list: Vec<u8>) -> usize {
    let text: &str = &*owned;
    let items: &[u8] = &*list;
    text.len() + items.len()
}

pub fn receiver(text: &str, items: &mut Vec<u8>) -> usize {
    items.clear();
    (*text).len() + (*items).len()
}

pub fn pointers(shared: std::rc::Rc<String>, boxed: Box<String>, atomic: std::sync::Arc<Vec<u8>>) -> usize {
    (*shared).len() + (*boxed).len() + (*atomic).len()
}

pub fn through_reference(shared: &std::rc::Rc<String>) -> usize {
    (**shared).len()
}

pub fn qualified(boxed: Box<String>) -> usize {
    String::len(&*boxed)
}

fn sized(item: &String) -> usize {
    item.len()
}

pub fn boxed_value(boxed: Box<String>) -> usize {
    sized(&*boxed)
}

// The parameter is a written type that no type argument decides: `&value` would be converted.
fn takes_buffer(out: &mut Vec<u8>) {
    out.push(0);
}

pub fn formatted(name: &str) -> usize {
    takes(&*format!("/{name}"))
}

pub fn shared_buffer(buffer: &std::cell::RefCell<Vec<u8>>, mut input: &[u8]) -> std::io::Result<usize> {
    takes_buffer(&mut *buffer.borrow_mut());
    use std::io::Read;
    input.read_to_end(&mut *buffer.borrow_mut())
}

pub trait Feed<K> {
    fn feed(&self, label: &str, key: K) -> usize;
}

impl Feed<u8> for Counter {
    fn feed(&self, label: &str, key: u8) -> usize {
        label.len() + usize::from(key)
    }
}

pub fn fed(counter: Counter, owned: String) -> usize {
    counter.feed(&*owned, 1)
}

pub struct Shelf<T>(Vec<T>);

impl<T> Shelf<T> {
    pub fn label(&self, text: &str) -> usize {
        self.0.len() + text.len()
    }

    pub fn total(&self) -> usize {
        self.0.len()
    }
}

pub fn labelled(shelf: &Shelf<u8>, owned: String) -> usize {
    shelf.label(&*owned)
}

pub trait Total {
    fn total_of(&self) -> usize;
}

impl<T> Total for &Shelf<T> {
    fn total_of(&self) -> usize {
        (*self).total()
    }
}
