use std::iter;

fn forever(values: &[u32]) {
    let a = (0..).count();
    let b = iter::repeat(1).sum::<u32>();
    let c = values.iter().cycle().last();
    let d = std::iter::repeat_with(|| 1).collect::<Vec<u32>>();
}
