fn log() {}

fn take<T>(_: T) {}

pub fn run() {
    take(log());
    take({ log(); });
}
