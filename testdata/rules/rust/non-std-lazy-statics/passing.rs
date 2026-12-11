use std::sync::LazyLock;

static NAMES: LazyLock<Vec<u8>> = LazyLock::new(Vec::new);

fn text() -> &'static str {
    "lazy_static! { static ref A: u8 = 1; }"
}
// lazy_static! { static ref A: u8 = 1; }
