fn show(value: &u32) {
    println!("{}", value);
    println!("{{:?}}");
    let text = format!("{:>5}", value);
    let note = "{:?}";
    // println!("{:?}", value);
    let _ = (text, note);
}
