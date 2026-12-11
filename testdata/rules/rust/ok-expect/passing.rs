use std::sync::Arc;

pub fn read(r: Result<i32, String>) -> i32 {
    r.expect("a number")
}

pub fn unwrap_shared<T>(shared: Arc<T>) -> T {
    Arc::try_unwrap(shared)
        .ok()
        .expect("the last owner of the value")
}

// r.ok().expect("a number")
pub const WARD_1032_IN_A_STRING: &str = r##"r.ok().expect("a number")"##;
