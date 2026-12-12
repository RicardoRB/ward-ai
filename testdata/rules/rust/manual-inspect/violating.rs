fn show(value: Option<String>) -> Option<String> {
    value.map(|v| {
        println!("got {v}");
        v
    })
}
fn report(result: Result<u32, String>) -> Result<u32, String> {
    result.map_err(|e| {
        eprintln!("failed: {e}");
        e
    })
}
