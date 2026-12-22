pub fn run() -> u32 {
    fn helper(x: u32) -> u32 {
        x + 1
    }
    let base = 1;
    helper(base)
}

// let base = 1; fn helper() {}
pub fn described() -> &'static str {
    "let base = 1; fn helper() {}"
}

pub fn checked(value: u8) -> u8 {
    let doubled = value * 2;
    assert!(doubled >= value);
    assert_eq!(doubled / 2, value);
    doubled
}

pub fn only_items() -> u32 {
    fn a() -> u32 {
        1
    }
    struct B;
    const C: u32 = 2;
    a() + C
}

pub fn items_in_a_closure_body() -> u32 {
    let make = || {
        fn inside() -> u32 {
            4
        }
        inside()
    };
    make()
}

pub fn items_first_in_each_block(flag: bool) -> u32 {
    if flag {
        fn yes() -> u32 {
            1
        }
        let n = yes();
        return n;
    }
    0
}

pub fn braced_macro_then_item() -> u32 {
    use std::cell::Cell;
    thread_local! {
        static COUNT: Cell<u32> = Cell::new(0);
    }
    struct Holder(u32);
    COUNT.with(|c| Holder(c.get()).0)
}

pub fn braced_custom_macro_then_fn() -> u32 {
    use std::cmp::max;
    declare_items! { alpha, beta }
    fn tail(a: u32) -> u32 {
        max(a, 1)
    }
    tail(2)
}

pub fn macro_with_semicolon_before_any_statement() -> u32 {
    declare_items! {};
    fn helper() {}
    1
}

pub fn empty_statement_between_items() -> u32 {
    struct A;;
    struct B;
    1
}
