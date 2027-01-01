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

fn each(items: &[u32]) -> Vec<u32> {
    items.iter().copied().map(|item| {
        record(item);
        item
    }).collect()
}
