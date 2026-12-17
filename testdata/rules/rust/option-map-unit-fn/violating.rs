fn log(value: Option<u32>, result: Result<u32, String>) {
    value.map(|inner| {
        println!("{inner}");
    });
    result.map(|inner| {
        println!("{inner}");
    });
}
