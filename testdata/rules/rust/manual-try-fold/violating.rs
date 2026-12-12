fn total(values: &[u32]) -> Option<u32> {
    values.iter().fold(Some(0), |acc, x| acc.and_then(|a| a.checked_add(*x)))
}
fn parsed(values: &[&str]) -> Result<u32, std::num::ParseIntError> {
    values.iter().fold(Ok(0), |acc, x| acc.and_then(|a| x.parse::<u32>().map(|v| a + v)))
}
