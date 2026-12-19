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

pub fn annotated_twice(name: &str) -> usize {
    let view: &&str = &name;
    view.len()
}

pub fn annotated_owned(name: String) -> usize {
    let view: &str = &name;
    view.len()
}

pub fn annotated_dynamic(name: &str) -> String {
    let view: &dyn Display = &name;
    view.to_string()
}

pub fn receiver_clone(name: &str) -> usize {
    let copy: &str = (&name).clone();
    copy.len()
}

pub fn receiver_owned(name: String) -> usize {
    (&name).len()
}

pub fn receiver_exclusive(name: &mut String) -> usize {
    (&name).len()
}
