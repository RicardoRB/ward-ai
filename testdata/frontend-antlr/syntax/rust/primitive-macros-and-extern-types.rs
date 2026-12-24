//! Macro calls named as primitive types, and extern types.

extern "C" {
    type Plain;
    pub type Opaque;
    #[cfg(unix)]
    pub(crate) type Handle;
    pub static VERSION: u32;
    pub(super) type Cursor;
    pub(in crate::ffi) type Table;
    pub fn open() -> u32;
}

unsafe extern "system" {
    /// Documented.
    pub type Session;
}

fn macros() {
    let plain = str![["text"]];
    let raw = str![[r#"
error: oops
"#]];
    let empty = str![];
    let braced = str! {"text"};
    check(str!("text"), char![..], u8!(1));
    assert_eq!(plain, str![["text"]]);
    let items = vec![bool!(), i32![0]];
}
