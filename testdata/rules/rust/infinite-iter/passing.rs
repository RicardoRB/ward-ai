use std::iter;

fn bounded(values: &[u32]) {
    let a = (0..10).count();
    let b = iter::repeat(1).take(3).sum::<u32>();
    let c = values.iter().cycle().take(5).last();
    let d = (0..).take(4).collect::<Vec<u32>>();
    let e = (0..).find(|n| n * n > 10);
    let text = "(0..).count()";
    // (0..).count()
    let _ = (a, b, c, d, e, text);
}
