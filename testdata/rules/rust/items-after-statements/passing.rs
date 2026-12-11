pub fn run() -> u32 {
    fn helper(x: u32) -> u32 {
        x + 1
    }
    let base = 1;
    helper(base)
}

// let base = 1; fn helper() {}
pub fn described() -> &'static str {
    "let base = 1; fn helper() {}"
}
