fn run(values: &[u32]) -> usize {
    values.iter().map(|v| println!("{v}")).count()
}
