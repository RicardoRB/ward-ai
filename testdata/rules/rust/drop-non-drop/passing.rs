struct Plain {
    count: u32,
}

struct Guard;

impl Drop for Guard {
    fn drop(&mut self) {}
}

struct Holder {
    name: String,
}

pub fn run(guard: Guard, holder: Holder, plain: &Plain, number: u32, names: Vec<u8>) {
    drop(guard);
    drop(holder);
    drop(plain);
    drop(number);
    drop(names);
    drop(());
}

pub fn generic<T>(value: T) {
    drop(value);
}

mod mine {
    pub fn drop<T>(_: T) {}
}

pub fn own(plain: Plain) {
    mine::drop(plain);
}

pub fn lets_go(plain: Plain) {
    let _kept = plain;
}
