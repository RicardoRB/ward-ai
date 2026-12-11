pub fn hang() {
    loop {
        std::hint::spin_loop();
    }
}

// loop {}
pub const WARD_1032_IN_A_STRING: &str = r##"loop {}"##;
