pub fn run() -> u32 {
    let base = 1;
    fn helper(x: u32) -> u32 {
        x + 1
    }
    helper(base)
}

pub fn after_leading_item() -> u32 {
    fn first() -> u32 {
        1
    }
    let base = first();
    struct Late;
    base
}

pub fn several_items() -> u32 {
    let base = 1;
    use std::cmp::max;
    const LIMIT: u32 = 3;
    max(base, LIMIT)
}

pub fn nested() -> u32 {
    let outer = 1;
    if outer > 0 {
        let inner = 2;
        fn deep() -> u32 {
            3
        }
        return deep() + inner;
    }
    outer
}

pub fn expression_first() -> u32 {
    println!("start");
    enum Mode {
        On,
    }
    1
}

pub fn two_runs() -> u32 {
    let a = 1;
    fn one() {}
    let b = 2;
    fn two() {}
    a + b
}
