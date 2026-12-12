fn pair(first: Option<u32>, second: Option<u32>) -> Option<(u32, u32)> {
    let sum = first.and_then(|a| second.map(|b| (b, a)));
    let note = "first.and_then(|a| second.map(|b| (a, b)))";
    // first.and_then(|a| second.map(|b| (a, b)))
    let _ = (sum, note);
    first.zip(second)
}
fn derived(first: Option<u32>) -> Option<(u32, u32)> {
    first.and_then(|a| half(a).map(|b| (a, b)))
}
fn half(value: u32) -> Option<u32> {
    value.checked_div(2)
}
