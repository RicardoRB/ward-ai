#[rustfmt::skip]
fn table() {}

#[cfg_attr(test, derive(Debug))]
struct Row;

fn text() -> &'static str {
    "#[cfg_attr(rustfmt, rustfmt_skip)]"
}
// #[cfg_attr(rustfmt, rustfmt_skip)]
