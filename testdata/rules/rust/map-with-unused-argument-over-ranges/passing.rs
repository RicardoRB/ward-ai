fn zeros(n: usize) -> Vec<u32> {
    std::iter::repeat_n(0, n).collect()
}

fn squares(n: u32) -> Vec<u32> {
    (0..n).map(|i| i * i).collect()
}

fn text() -> &'static str {
    "(0..n).map(|_| 0)"
}
// (0..n).map(|_| 0)
