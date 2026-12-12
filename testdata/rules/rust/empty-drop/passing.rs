struct Guard;

impl Drop for Guard {
    fn drop(&mut self) {
        release();
    }
}

fn release() {}

struct Plain;

impl Plain {
    fn drop(&mut self) {}
}

fn text() -> &'static str {
    "impl Drop for Guard { fn drop(&mut self) {} }"
}
// impl Drop for Guard { fn drop(&mut self) {} }
