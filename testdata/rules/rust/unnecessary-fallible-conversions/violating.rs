use std::convert::{TryFrom, TryInto};

pub fn widen(small: u8) -> u32 {
    small.try_into().unwrap()
}

pub fn widen_from(small: u16) -> u64 {
    u64::try_from(small).unwrap()
}

pub fn index(small: u8) -> usize {
    usize::try_from(small).unwrap()
}

pub fn widen_path(small: u8) -> u32 {
    TryInto::try_into(small).unwrap()
}

pub fn widen_trait(small: u16) -> u64 {
    TryFrom::try_from(small).unwrap()
}

pub struct Name(pub u8);

pub struct Label(pub u8);

impl From<Name> for Label {
    fn from(name: Name) -> Self {
        Label(name.0)
    }
}

impl<'a> From<&'a Name> for Label {
    fn from(name: &'a Name) -> Self {
        Label(name.0)
    }
}

impl TryFrom<&str> for Label {
    type Error = std::num::ParseIntError;

    fn try_from(text: &str) -> Result<Self, Self::Error> {
        text.parse().map(Label)
    }
}

pub fn named(name: Name) -> bool {
    Label::try_from(&name).is_err() || Label::try_from(name).is_err()
}

pub fn annotated_name(name: Name) -> bool {
    let label: Result<Label, _> = name.try_into();
    label.is_err()
}

pub struct Size(pub usize);

impl<S: AsRef<[u8]>> From<S> for Size {
    fn from(bytes: S) -> Self {
        Size(bytes.as_ref().len())
    }
}

pub fn size(text: &str) -> usize {
    Size::try_from(text).map_or(0, |size| size.0)
}
