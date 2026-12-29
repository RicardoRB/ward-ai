use std::path::Path;

fn takes(text: &str) -> usize {
    text.len()
}

fn takes_string(text: &String) -> usize {
    text.len()
}

fn generic<T: AsRef<str> + ?Sized>(text: &T) -> usize {
    text.as_ref().len()
}

fn open(path: &impl AsRef<Path>) -> bool {
    path.as_ref().exists()
}

pub fn run(owned: String, borrowed: &String, raw: *const str, boxed: Box<String>) -> usize {
    let held: &str = &owned;
    takes(&owned) + takes(borrowed) + takes(&boxed) + takes_string(&boxed) + generic(&*owned) + held.len()
        + unsafe { takes(&*raw) }
}

pub fn exists(path: Box<String>) -> bool {
    open(&*path)
}

pub fn annotated_needed(owned: String, raw: Box<str>) -> usize {
    let text = &*owned;
    let held: &String = &owned;
    let from_box: &str = &raw;
    let wider: &dyn std::fmt::Debug = &*std::rc::Rc::new(owned.len());
    text.len() + held.len() + from_box.len() + format!("{wider:?}").len()
}

pub fn receiver_needed(text: &String, shared: &std::rc::Rc<String>) -> usize {
    let copy: String = (*text).clone();
    let kept: String = (**shared).clone();
    shared.len() + copy.len() + kept.len() + text.len()
}

struct Meter;

impl Meter {
    fn len(&self) -> usize {
        1
    }
}

pub fn pointer_needed(shared: std::rc::Rc<String>, boxed: Box<String>, meter: Box<Meter>) -> usize {
    let copy: String = (*shared).clone();
    let text = (*boxed).to_string();
    copy.len() + text.len() + (**boxed).len() + meter.len()
}

pub fn through_trait_path(mut cursor: std::pin::Pin<&mut std::io::Cursor<Vec<u8>>>, data: &[u8]) -> std::io::Result<usize> {
    std::io::Write::write(&mut *cursor, data)
}

pub trait Poll {
    fn go(self: std::pin::Pin<&mut Self>, data: &[u8]) -> std::io::Result<usize>;
    fn flush(self: std::pin::Pin<&mut Self>) -> std::io::Result<()>;
}

impl Poll for std::io::Cursor<Vec<u8>> {
    fn go(mut self: std::pin::Pin<&mut Self>, data: &[u8]) -> std::io::Result<usize> {
        std::io::Write::write(&mut *self, data)
    }

    fn flush(mut self: std::pin::Pin<&mut Self>) -> std::io::Result<()> {
        std::io::Write::flush(&mut *self)
    }
}

pub trait Sinkish {
    fn put(self: std::pin::Pin<&mut Self>, data: &[u8]) -> std::io::Result<usize>;
}

impl Sinkish for std::io::Cursor<&mut [u8]> {
    fn put(mut self: std::pin::Pin<&mut Self>, data: &[u8]) -> std::io::Result<usize> {
        std::io::Write::write(&mut *self, data)
    }
}

// `&boxed` would ask the box to implement the trait.
pub trait Shown {
    fn show(&self) -> usize;
}

fn shown(item: &dyn Shown) -> usize {
    item.show()
}

fn changed(item: &mut dyn Shown) -> usize {
    item.show()
}

pub fn boxed_trait_object(mut boxed: Box<dyn Shown>, shared: std::rc::Rc<dyn Shown>) -> usize {
    shown(&*boxed) + changed(&mut *boxed) + shown(&*shared)
}

// A trait that takes its parameter by a type argument: the argument decides which impl runs, so
// without the `*` there is no impl, or the call reaches another one.
pub struct Route(String);

impl From<&str> for Route {
    fn from(text: &str) -> Self {
        Route(text.to_owned())
    }
}

impl From<String> for Route {
    fn from(text: String) -> Self {
        Route(text)
    }
}

pub fn routed(name: &str) -> Route {
    Route::from(&*format!("/{name}"))
}

pub fn copied(name: &Box<str>, items: &Box<[u8]>) -> (Box<str>, Box<[u8]>) {
    (Box::from(&**name), Box::from(&**items))
}

pub fn joined(route: &mut Route, more: Box<str>) -> usize {
    route.0.extend(std::iter::once(&*more));
    route.0.len()
}

pub struct Word(String);

impl std::ops::Deref for Word {
    type Target = str;

    fn deref(&self) -> &str {
        &self.0
    }
}

// `self.eq(other)` and `self.partial_cmp(other)` would call themselves for ever.
impl PartialEq<Word> for str {
    fn eq(&self, other: &Word) -> bool {
        self.eq(&**other)
    }
}

impl PartialOrd<Word> for str {
    fn partial_cmp(&self, other: &Word) -> Option<std::cmp::Ordering> {
        self.partial_cmp(&**other)
    }
}

pub trait Holds<K: ?Sized> {
    fn holds(&self, key: &K) -> bool;
}

pub struct Table;

impl Holds<str> for Table {
    fn holds(&self, key: &str) -> bool {
        key.is_empty()
    }
}

impl Holds<[u8]> for Table {
    fn holds(&self, key: &[u8]) -> bool {
        key.is_empty()
    }
}

pub fn held_key(table: Table, name: Box<str>) -> bool {
    table.holds(&*name)
}

pub struct Lens<'a, T: ?Sized>(&'a T);

impl<'a, T: ?Sized> Lens<'a, T> {
    pub fn over(value: &'a T) -> Self {
        Lens(value)
    }

    pub fn width(&self) -> usize {
        std::mem::size_of_val(self.0)
    }
}

// The argument is the type argument: `&name` would measure the box, not the text.
pub fn width(name: &Box<str>) -> usize {
    Lens::over(&**name).width()
}
