fn log() {}

fn take(_: u8) {}

pub fn run() {
    take(log());
    take({ log(); });
}
