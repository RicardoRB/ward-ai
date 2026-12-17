#[no_mangle]
pub extern "C" fn entry() {}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn other() {}

fn plain() {}

fn text() -> &'static str {
    "#[no_mangle] fn entry() {}"
}
// #[no_mangle] fn entry() {}
