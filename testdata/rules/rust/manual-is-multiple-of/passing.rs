fn even(a: u32, b: u32) -> bool {
    let odd = a % 2 == 1;
    let scaled = a % b > 0;
    let multiple = a.is_multiple_of(b);
    let sum = a + b == 0;
    let text = "a % 2 == 0";
    // a % 2 == 0
    odd && scaled && multiple && sum && text.is_empty()
}

fn signed(idx: i32, key: &i64, total: usize) -> bool {
    let val = next_value();
    let mut found = idx % 2 == 0 || key % 2 == 0 || val % 2 == 0;
    for i in 0..50 {
        found |= i % 2 == 0 && cast(i as u64);
    }
    for (_, count) in pairs(total) {
        found |= count % 4 == 0;
    }
    found
}

fn signed_items(v: &[i32], n: i32, unknown: Items) {
    let _ = v.iter().filter(|x| *x % 2 == 0);
    let _ = (1..n).filter(|d| d % 3 == 0);
    let _ = v.iter().all(|x| x % 4 == 0);
    for (i, x) in v.iter().enumerate().skip(1) {
        check(x % 2 == 0, i);
    }
    let _ = v.iter().enumerate().filter(|(_, x)| *x % 2 == 0);
    let _ = unknown.iter().filter(|x| x % 2 == 0);
}

fn bound_again_by_a_field(v: &[u32]) {
    let _ = v.iter().map(|x| x + 1);
    let Point { x, .. } = point();
    check(x % 2 == 0);
}

fn bound_again_in_an_arm(v: &[u32]) {
    let _ = v.iter().map(|x| x + 1);
    match point() {
        Point { x } => check(x % 2 == 0),
    }
}

fn a_closure_inside_an_argument(v: &[u32], w: Custom) {
    let _ = v.iter().map(wrap(|x| x % 2 == 0));
    let _ = v.iter().any(|| w.all(|y| y % 2 == 0));
}
