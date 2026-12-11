#[no_mangle]
pub static VERSION: u32 = 1;

#[no_mangle]
pub extern "C" fn entry() {}

const LIMIT: u32 = 2;

// #[no_mangle] const X: u32 = 1;
pub fn described() -> &'static str {
    "#[no_mangle] const X: u32 = 1;"
}
