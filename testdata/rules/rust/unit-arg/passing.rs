fn log() {}

fn take<T>(_: T) {}

fn quiet(_: ()) {}

fn value() -> u8 {
    1
}

pub fn run() {
    take(value());
    take({ log(); 1 });
    quiet(log());
    quiet(());
}

pub fn tail_is_a_value(flag: bool) {
    take(if flag {
        match flag {
            true => 1,
            false => 2,
        }
    } else {
        3
    });
    take(match flag {
        true => value(),
        false => 0,
    });
}
