use std::fmt::Display;

fn takes(text: &str) -> usize {
    text.len()
}

fn twice(text: &&str) -> usize {
    text.len()
}

fn generic<T: Display>(value: T) -> usize {
    value.to_string().len()
}

fn generic_ref<T: Display>(value: &T) -> usize {
    value.to_string().len()
}

fn dynamic(value: &dyn Display) -> usize {
    value.to_string().len()
}

fn anything(value: &impl Display) -> usize {
    value.to_string().len()
}

pub fn direct(name: &str) -> usize {
    takes(name)
}

pub fn owned(name: String) -> usize {
    takes(&name)
}

pub fn needed(name: &str) -> usize {
    twice(&name)
}

pub fn generics(name: &str) -> usize {
    generic(&name) + generic_ref(&name) + anything(&name)
}

pub fn unsized_coercion(name: &str) -> usize {
    dynamic(&name)
}

pub fn wrapped(name: &str) -> Option<&&str> {
    Some(&name)
}

pub fn exclusive(name: &mut String) -> usize {
    takes(&name)
}

pub fn unknown(name: &Missing) -> usize {
    takes(&name)
}
