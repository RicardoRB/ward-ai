fn endless(f: fn(&u32) -> bool) -> usize {
    let a = (0..).take_while(f).count();
    let b: Vec<u32> = std::iter::repeat(1u32).filter(f).collect();
    let c = [1, 2].iter().cycle().skip_while(|n| **n > 1).count();
    a + b.len() + c
}
