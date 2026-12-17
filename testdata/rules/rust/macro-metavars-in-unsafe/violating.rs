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
