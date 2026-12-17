pub(crate) fn top() -> u32 {
    1
}

pub mod open {
    pub(crate) fn helper() -> u32 {
        1
    }
}

mod inner {
    pub fn helper() -> u32 {
        1
    }
}

pub fn text() -> &'static str {
    // mod m { pub(crate) fn f() {} }
    "mod m { pub(crate) fn f() {} }"
}
