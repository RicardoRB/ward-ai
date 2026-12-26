use std::borrow::Cow;

pub fn contents(text: Cow<str>) -> String {
    text.into_owned()
}

pub fn duplicate<'a>(text: &Cow<'a, str>) -> Cow<'a, str> {
    text.clone()
}

pub fn of_str(text: &str) -> String {
    text.to_owned()
}

pub fn of_slice(bytes: &[u8]) -> Vec<u8> {
    bytes.to_owned()
}

pub fn unknown(value: &Missing) -> Missing {
    value.to_owned()
}
