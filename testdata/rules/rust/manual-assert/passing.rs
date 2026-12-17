fn check(a: u32, b: Option<u32>) {
    if a > 1 {
        panic!("a is large");
    } else {
        println!("fine");
    }
    if a == 0 {
        println!("zero");
        panic!("a is zero");
    }
    if let Some(value) = b {
        panic!("{value}");
    }
    if a == 1 {
        println!("one");
    } else if a == 2 {
        panic!("two");
    }
    let text = "if a > b { panic!(); }";
    // if a > b { panic!(); }
    assert!(text.len() > 1);
}
