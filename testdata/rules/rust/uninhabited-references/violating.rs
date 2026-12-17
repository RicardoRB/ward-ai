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
