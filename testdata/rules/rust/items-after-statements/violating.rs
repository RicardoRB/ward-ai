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

pub fn let_before_braced_macro() -> u32 {
    let seed = 1;
    thread_local! {
        static COUNT: u32 = 0;
    }
    struct Late(u32);
    Late(seed).0
}

pub fn item_after_semicolon_macro() -> u32 {
    assert!(true);
    struct AfterAssert;
    1
}

pub fn call_macro_then_item() -> u32 {
    declare_items!(alpha);
    fn late() {}
    1
}

pub fn after_a_braced_macro_with_semicolon() -> u32 {
    let x = 1;
    declare_items! {};
    fn helper() {}
    x
}

pub fn after_an_empty_statement() -> u32 {
    let x = 1;;
    struct Late;
    x
}
