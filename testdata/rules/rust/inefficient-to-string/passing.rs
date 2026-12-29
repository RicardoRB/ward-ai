use std::borrow::Cow;

pub fn show(first: &str, second: &String, third: &&u32, fourth: &Cow<str>) -> (String, String, String, String) {
    (first.to_string(), second.to_string(), third.to_string(), fourth.to_string())
}

pub fn dereferenced(first: &&str) -> String {
    (**first).to_string()
}

struct Mine;

impl Mine {
    fn to_string(&self) -> String {
        String::new()
    }
}

pub fn own(mine: &&Mine) -> String {
    mine.to_string()
}

pub fn borrowed_twice(first: &&str, second: &&&str) -> (String, String) {
    (first.to_string(), second.to_string())
}

pub fn listed(words: &[&str]) -> Vec<String> {
    words.iter().map(|word| word.to_string()).collect()
}

pub fn fixed(name: &&'static str) -> String {
    name.to_string()
}
