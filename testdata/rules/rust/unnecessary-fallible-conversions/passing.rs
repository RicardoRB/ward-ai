use std::convert::{TryFrom, TryInto};

pub fn narrow(big: u64) -> u32 {
    big.try_into().unwrap()
}

pub fn narrow_from(big: i32) -> u8 {
    u8::try_from(big).unwrap()
}

pub fn index(wide: u32) -> usize {
    usize::try_from(wide).unwrap()
}

pub fn sign(value: i32) -> u32 {
    value.try_into().unwrap()
}

pub struct Even(u32);

impl TryFrom<u32> for Even {
    type Error = std::convert::Infallible;

    fn try_from(value: u32) -> Result<Self, Self::Error> {
        Ok(Even(value))
    }
}

pub fn make(value: u32) -> Even {
    Even::try_from(value).unwrap()
}

pub fn infallible(small: u8) -> u32 {
    small.into()
}

pub fn unknown(value: Missing) -> u32 {
    value.try_into().unwrap()
}

pub fn narrow_path(big: u64) -> u32 {
    TryInto::try_into(big).unwrap()
}

pub fn narrow_trait(big: i64) -> u8 {
    TryFrom::try_from(big).unwrap()
}

pub fn unknown_path(value: Missing) -> u32 {
    TryInto::try_into(value).unwrap()
}

pub struct Other(pub u8);

// The target has a `From`, but not for the type of this argument, and its own `TryFrom` can fail.
pub struct Label(pub u8);

impl From<&Other> for Label {
    fn from(other: &Other) -> Self {
        Label(other.0)
    }
}

impl<'a> TryFrom<&'a str> for Label {
    type Error = std::num::ParseIntError;

    fn try_from(text: &'a str) -> Result<Self, Self::Error> {
        text.parse().map(Label)
    }
}

pub fn parsed(text: &str) -> bool {
    Label::try_from(text).is_err()
}

pub fn annotated(text: &str) -> bool {
    let label: Result<Label, _> = text.try_into();
    label.is_err()
}

pub fn parsed_path(text: &'static str) -> bool {
    TryInto::<Label>::try_into(text).is_err() || <Label as TryFrom<&str>>::try_from(text).is_err()
}

// A `From` of a type the analyzer does not know might be one of any type.
pub struct Token(pub u8);

impl From<&Generated> for Token {
    fn from(_: &Generated) -> Self {
        Token(0)
    }
}

impl TryFrom<&str> for Token {
    type Error = std::num::ParseIntError;

    fn try_from(text: &str) -> Result<Self, Self::Error> {
        text.parse().map(Token)
    }
}

pub fn token(text: &str) -> bool {
    Token::try_from(text).is_err()
}

pub fn token_into(text: &str) -> bool {
    let token: Result<Token, _> = text.try_into();
    token.is_err()
}

// Owned and borrowed are two sources: `From<&str>` says nothing of `String`.
pub struct Port(pub u16);

impl From<&Port> for Port {
    fn from(port: &Port) -> Self {
        Port(port.0)
    }
}

impl TryFrom<String> for Port {
    type Error = std::num::ParseIntError;

    fn try_from(text: String) -> Result<Self, Self::Error> {
        text.parse().map(Port)
    }
}

pub fn port(text: String) -> bool {
    Port::try_from(text).is_err()
}

pub struct Count(pub usize);

impl<T: Into<u64>> From<Vec<T>> for Count {
    fn from(items: Vec<T>) -> Self {
        Count(items.len())
    }
}

impl TryFrom<&str> for Count {
    type Error = std::num::ParseIntError;

    fn try_from(text: &str) -> Result<Self, Self::Error> {
        text.parse().map(Count)
    }
}

pub fn count(text: &str) -> bool {
    Count::try_from(text).is_err()
}

pub fn unknown_target(text: &str) -> bool {
    Absent::try_from(text).is_err()
}
