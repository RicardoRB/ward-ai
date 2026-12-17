mod other;

pub fn run(input: &str) -> usize {
    inner(input) + 1
}

fn inner(input: &str) -> usize {
    input.len()
}
