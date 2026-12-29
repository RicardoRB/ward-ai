use std::borrow::Cow;

pub fn show(first: &&String, second: &&Cow<str>, third: &&&String) -> (String, String, String) {
    (first.to_string(), second.to_string(), third.to_string())
}
