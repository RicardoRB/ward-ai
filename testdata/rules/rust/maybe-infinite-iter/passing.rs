fn bounded(f: fn(&u32) -> bool) -> usize {
    let a = (0..10).take_while(f).count();
    let b: Vec<u32> = std::iter::repeat(1u32).take(3).filter(f).collect();
    let c = (0..).take(5).filter(f).count();
    let text = "(0..).take_while(f).count()";
    // (0..).take_while(f).count()
    let _ = text;
    a + b.len() + c
}
