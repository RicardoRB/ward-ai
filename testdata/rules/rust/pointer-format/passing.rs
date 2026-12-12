fn show(value: &u32) {
    println!("{}", value);
    println!("{{:p}}");
    let text = format!("{:?}", value);
    let note = "{:p}";
    // println!("{:p}", value);
    let _ = (text, note);
}
