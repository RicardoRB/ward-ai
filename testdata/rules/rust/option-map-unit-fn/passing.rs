fn log(value: Option<u32>) -> Option<u32> {
    let doubled = value.map(|inner| {
        println!("{inner}");
        inner * 2
    });
    if let Some(inner) = value {
        println!("{inner}");
    }
    let text = "value.map(|inner| { f(inner); });";
    // value.map(|inner| { f(inner); });
    let _ = text;
    doubled
}
