fn main() {
    println!("once");
    helper();
}

fn helper() {
    let text = "main();";
    // main();
    let _ = text;
}
