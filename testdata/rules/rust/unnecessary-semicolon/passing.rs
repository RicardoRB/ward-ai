fn run(x: u32) -> u32 {
    if x > 1 {
        println!("big");
    }
    match x {
        0 => println!("zero"),
        _ => {}
    }
    let y = if x > 2 { 1 } else { 2 };
    // if x > 1 { };
    let text = "if x > 1 { };";
    let _ = text;
    y
}
