fn show(value: Option<String>) -> Option<String> {
    let kept = value.clone().map(|mut v| {
        v.push('!');
        v
    });
    let length = value.clone().map(|v| {
        println!("got {v}");
        v.len()
    });
    let note = "value.map(|v| { println!(v); v })";
    // value.map(|v| { println!(v); v })
    let _ = (kept, length, note);
    value.inspect(|v| println!("got {v}"))
}

fn narrowed(value: Option<Option<u32>>, limit: u32) -> Option<Option<u32>> {
    value.map(|inner| {
        let inner = inner.filter(|n| *n < limit);
        println!("kept {inner:?}");
        inner
    })
}
