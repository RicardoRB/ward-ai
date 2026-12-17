#[must_use]
fn value() -> u32 {
    1
}

fn plain() {}

struct Task;

impl Task {
    #[must_use]
    pub fn count(&self) -> u32 {
        1
    }
}

fn text() -> &'static str {
    "#[must_use] fn run() {}"
}
// #[must_use] fn run() {}
