pub fn parse(input: &str) -> Result<usize, String> {
    Ok(input.len())
}

fn checked(input: &str) -> Result<usize, String> {
    if input.is_empty() {
        return Err(String::new());
    }
    Ok(input.len())
}

trait Source {
    fn first(&self) -> Option<u8>;
}

struct Holder;

impl Source for Holder {
    fn first(&self) -> Option<u8> {
        Some(1)
    }
}

// fn parse() -> Result<usize, String> { Ok(1) } in a comment
const NOTE: &str = "fn parse() -> Result<usize, String> { Ok(1) }";
