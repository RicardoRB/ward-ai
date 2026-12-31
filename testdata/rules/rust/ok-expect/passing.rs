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

impl<T, E> Collect<Result<T, E>> for Vec<T> {
    type Inner = Result<Vec<T>, E>;

    fn extend(collection: &mut Self::Inner, item: T) {
        collection.as_mut().ok().expect("invalid state").push(item);
    }
}

fn first<T, E: Display>(result: Result<T, E>) -> T {
    result.ok().expect("a value")
}

// The parameter that the statement shadows states the generic error type.
impl<T, E> Extend<T> for Result<Vec<T>, E> {
    type Target = Result<Vec<T>, E>;

    fn push(target: &mut Self::Target, item: T) {
        let target = target.as_mut().ok().expect("invalid state");
        target.push(item);
    }
}
