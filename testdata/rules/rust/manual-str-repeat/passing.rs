use std::iter;

fn dashes(count: usize) -> (String, Vec<char>) {
    let a = "-".repeat(count);
    let b = iter::repeat('=').take(count).collect::<Vec<char>>();
    let c = iter::repeat("-").take(count).collect::<Vec<_>>();
    let text = "iter::repeat(\"-\").take(count).collect::<String>()";
    // iter::repeat("-").take(count).collect::<String>()
    let _ = (c, text);
    (a, b)
}
