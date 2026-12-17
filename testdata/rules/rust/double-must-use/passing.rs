#[must_use]
fn double(value: u32) -> u32 {
    value * 2
}

#[must_use = "the text may be rejected"]
fn parse(text: &str) -> Result<u32, String> {
    text.parse().map_err(|_| String::new())
}

fn plain(text: &str) -> Result<u32, String> {
    text.parse().map_err(|_| String::new())
}

fn text() -> &'static str {
    // #[must_use] fn f() -> Result<u8, u8>
    "#[must_use] fn f() -> Result<u8, u8>"
}
