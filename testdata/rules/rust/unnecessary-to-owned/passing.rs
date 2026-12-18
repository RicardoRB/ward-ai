use std::path::Path;

fn takes(text: &str) -> usize {
    text.len()
}

fn takes_string(text: &String) -> usize {
    text.len()
}

fn generic<T: AsRef<str>>(text: T) -> usize {
    text.as_ref().len()
}

pub fn direct(name: &str) -> usize {
    takes(name)
}

pub fn owner_needed(name: &str) -> usize {
    takes_string(&name.to_string())
}

pub fn number() -> usize {
    takes(&42.to_string())
}

pub fn kept(name: &str) -> usize {
    let owned = name.to_string();
    takes(&owned)
}

pub fn generic_argument(name: &str) -> usize {
    generic(&name.to_string())
}

pub fn same_type(path: &Path) -> bool {
    path.exists()
}

pub fn unknown(name: &Missing) -> usize {
    takes(&name.to_string())
}

pub fn pattern_owned(text: &str, needle: &str) -> bool {
    let wanted = needle.to_string();
    text.contains(&wanted) && text.contains(needle)
}

pub fn pattern_number(text: &str) -> bool {
    text.contains(&7.to_string())
}

pub fn pattern_generic(text: &str, needle: &Missing) -> bool {
    text.contains(&needle.to_string())
}

pub fn length_of_owned(name: String) -> usize {
    name.len()
}

pub fn changed(values: &[u32]) -> Vec<u32> {
    let mut copy = values.to_vec();
    copy.sort();
    copy
}

pub fn sorted(values: &[u32]) -> Vec<u32> {
    let mut copy = values.to_vec();
    copy.reverse();
    copy
}

pub fn sorted_temporary(values: &[u32]) -> usize {
    values.to_vec().into_iter().count()
}

pub fn walk_owned(values: Vec<u32>) -> u32 {
    let mut total = 0;
    for value in values.iter() {
        total += value;
    }
    for value in values {
        total += value;
    }
    total
}

pub fn walk_made(count: u32) -> u32 {
    let mut total = 0;
    for value in (0..count).collect::<Vec<u32>>() {
        total += value;
    }
    total
}

pub fn snapshot(values: &mut Vec<u32>) {
    for value in &values.to_vec() {
        values.push(*value);
    }
}

pub fn snapshot_by_value(values: &mut Vec<u32>) {
    for value in values.to_vec() {
        values.push(value);
    }
}

pub struct Holder {
    items: Vec<u32>,
}

impl Holder {
    pub fn total(&self) -> u32 {
        let mut total = 0;
        for value in self.items.to_vec() {
            total += value;
        }
        total
    }
}

pub fn length_of_copy(name: &str) -> usize {
    let size = name.to_string().len();
    size
}

fn measure<T: AsRef<str>>(text: T) -> usize {
    text.as_ref().len()
}

fn keep<T: AsRef<str> + 'static>(text: T) -> usize {
    text.as_ref().len()
}

fn pair<T: AsRef<str>>(first: T, second: T) -> usize {
    first.as_ref().len() + second.as_ref().len()
}

fn consume<T: Into<String>>(text: T) -> String {
    text.into()
}

pub fn generic_needed(name: &str, owned: &String, number: i32) -> usize {
    keep(name.to_string()) + pair(name.to_string(), String::new()) + measure(owned.to_string()) + measure(number.to_string()) + consume(name.to_string()).len()
}

pub fn tail_needed(name: &str) -> String {
    let copy = name.to_string();
    copy.trim().to_owned() + name
}
