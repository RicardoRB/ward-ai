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
