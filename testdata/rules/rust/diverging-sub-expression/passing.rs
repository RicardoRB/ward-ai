fn jumps(a: i32, items: &[i32]) -> i32 {
    let ok = a > 1 && return_early();
    if a < 0 {
        return 1;
    }
    for item in items {
        if *item == 0 {
            continue;
        }
    }
    let text = "a + return 1";
    // a + return 1
    let _ = text;
    ok as i32 + pick(1, a) + helper(|| return_early())
}
