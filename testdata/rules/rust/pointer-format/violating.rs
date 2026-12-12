fn show(value: &u32, other: *const u8) {
    println!("{:p}", value);
    let text = format!("at {other:p} now");
    eprintln!("{:#p} and {:?}", other, value);
}
