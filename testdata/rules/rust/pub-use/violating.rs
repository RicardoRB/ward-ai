mod inner {
    pub fn helper() {}
}

pub use inner::helper;

pub use self::inner as renamed;
