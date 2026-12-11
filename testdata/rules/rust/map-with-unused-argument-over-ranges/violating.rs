fn zeros(n: usize) -> Vec<u32> {
    (0..n).map(|_| 0).collect()
}
// stays high certainty: the receiver is a range expression
