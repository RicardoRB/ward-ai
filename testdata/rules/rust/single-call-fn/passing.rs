pub fn run(input: &str) -> usize {
    twice(input) + twice("a") + shared() + shared()
}

fn twice(input: &str) -> usize {
    input.len() * 2
}

fn shared() -> usize {
    1
}

fn never_called() -> usize {
    2
}

pub fn exported(input: &str) -> usize {
    input.len()
}

pub struct Wrapper(usize);

impl Wrapper {
    fn size(&self) -> usize {
        self.0
    }
}

pub fn method(wrapper: &Wrapper) -> usize {
    wrapper.size()
}

fn main() {
    run("a");
}

#[test]
fn checks() {
    assert_eq!(run("a"), 3);
}

fn counter(items: &[u8]) -> usize {
    items.len()
}

pub fn mapped(lists: &[Vec<u8>]) -> Vec<usize> {
    lists.iter().map(|list| counter(list)).chain(lists.iter().map(|list| counter(list))).collect()
}

#[cfg(all(test, unix))]
fn only_here() -> u8 {
    1
}

#[cfg(all(test, unix))]
fn only_caller() -> u8 {
    only_here()
}
