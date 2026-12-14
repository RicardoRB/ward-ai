macro_rules! log_all {
    ($($arg:tt)*) => {};
}

fn show(name: &str) -> String {
    println!("Foo={}", 1);
    println!(
        "Foo={}",
        1,
    );
    println!("Foo={}", 1
    ,);
    log_all!("a", 1,);
    let list = vec![1, 2,];
    format!("{}", name)
}
