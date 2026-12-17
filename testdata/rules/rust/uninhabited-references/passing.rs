use std::convert::Infallible;

pub fn by_value(never: Infallible) -> Infallible {
    never
}

pub fn takes(never: &Infallible) -> u8 {
    match *never {}
}

pub fn text() -> &'static str {
    "text"
}

pub fn unit() -> &'static () {
    &()
}

pub fn result() -> Result<u8, Infallible> {
    Ok(1)
}
