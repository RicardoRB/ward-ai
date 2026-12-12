struct Row {
    name: String,
}
fn show(name: &str, count: u32, row: Row) {
    println!("{name} has {count}");
    println!("{}", row.name);
    println!("{} {}", name, count + 1);
    println!("{}", count + 1);
    let note = "println!(\"{}\", name)";
    // println!("{}", name);
    let _ = note;
}
