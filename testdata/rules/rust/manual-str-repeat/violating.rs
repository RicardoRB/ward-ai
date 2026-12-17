use std::iter;

fn dashes(count: usize) -> (String, String) {
    let a = iter::repeat("-").take(count).collect::<String>();
    let b = std::iter::repeat('=').take(count).collect::<String>();
    (a, b)
}
