fn parse(input: &str) -> Result<usize, String> {
    Ok(input.len())
}

struct Holder;

impl Holder {
    fn first(&self) -> Option<u8> {
        Some(1)
    }
}
