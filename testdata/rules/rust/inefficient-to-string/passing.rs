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
