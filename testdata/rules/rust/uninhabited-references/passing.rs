use std::convert::Infallible;

pub enum Single {
    Only,
}

pub enum Choice {
    Yes,
    No,
}

pub fn by_value(never: Infallible) -> Infallible {
    never
}

pub fn text() -> &'static str {
    "text"
}

pub fn unit() -> &'static () {
    &()
}

pub fn single() -> &'static Single {
    &Single::Only
}

pub fn choice(c: &Choice) -> &Choice {
    c
}

pub fn result() -> Result<u8, Infallible> {
    Ok(1)
}

pub fn read(c: &Choice) -> u8 {
    match *c {
        Choice::Yes => 1,
        Choice::No => 0,
    }
}

pub fn unknown(x: &Unknown) -> u8 {
    let _ = *x;
    0
}

pub fn elsewhere() -> &'static Unknown {
    loop {}
}

pub trait Maker {
    fn make() -> &'static Infallible;
}

pub struct Holder(Option<Infallible>, u8);

pub fn holder() -> &'static Holder {
    loop {}
}

pub enum Maybe {
    Nothing,
    Gone(Infallible),
}

pub fn maybe(m: &Maybe) -> &Maybe {
    m
}

pub struct Boxed<T>(T);

pub fn generic_holder<T>(value: &Boxed<T>) -> &Boxed<T> {
    value
}
