macro_rules! read_raw {
    ($ptr:expr) => {
        unsafe { *$ptr }
    };
}
macro_rules! call_raw {
    ($f:expr, $arg:expr) => {{
        let r = 1;
        unsafe { $f($arg) + r }
    }};
}

macro_rules! mixed {
    ($method:ident, $value:expr) => {
        unsafe { target.$method($value) }
    };
}
macro_rules! tokens {
    ($($code:tt)*) => {
        unsafe { $($code)* }
    };
}
