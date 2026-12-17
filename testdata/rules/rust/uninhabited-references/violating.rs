use std::convert::Infallible;

pub fn make() -> &'static Infallible {
    unsafe { std::mem::transmute(&()) }
}

pub fn make_mut<'a>() -> &'a mut Infallible {
    unsafe { std::mem::transmute(&mut ()) }
}

pub fn make_path() -> &'static std::convert::Infallible {
    unsafe { std::mem::transmute(&()) }
}

pub enum Never {}

pub fn make_own() -> &'static Never {
    unsafe { std::mem::transmute(&()) }
}

pub type Gone = Infallible;

pub fn make_alias() -> &'static Gone {
    unsafe { std::mem::transmute(&()) }
}

pub fn takes(never: &Infallible) -> u8 {
    match *never {}
}

pub fn takes_own(never: &Never) -> u8 {
    match *never {}
}
