struct Plain {
    count: u32,
}

struct Guard;

impl Drop for Guard {
    fn drop(&mut self) {}
}

pub fn run(guard: Guard, text: String, plain: &Plain, number: u32) {
    std::mem::forget(guard);
    std::mem::forget(text);
    std::mem::forget(plain);
    std::mem::forget(number);
}

pub fn generic<T>(value: T) {
    std::mem::forget(value);
}

mod mine {
    pub fn forget<T>(_: T) {}
}

pub fn own(plain: Plain) {
    mine::forget(plain);
}
