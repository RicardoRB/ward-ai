mod inner {
    pub fn helper() {}
}

use inner::helper;

pub(crate) use self::inner as renamed;

pub fn call() {
    helper();
}

fn text() -> &'static str {
    "pub use inner::helper;"
}
// pub use inner::helper;
