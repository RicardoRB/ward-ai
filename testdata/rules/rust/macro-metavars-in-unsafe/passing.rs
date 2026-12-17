macro_rules! read_raw {
    ($ptr:expr) => {{
        let pointer = $ptr;
        unsafe { *pointer }
    }};
}
macro_rules! zero {
    () => {
        unsafe { core::mem::zeroed::<u32>() }
    };
}

// unsafe { *$ptr } in a comment
const NOTE: &str = "unsafe { *$ptr }";
