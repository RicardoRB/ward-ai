fn log() {}

fn take(_: u8) {}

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
