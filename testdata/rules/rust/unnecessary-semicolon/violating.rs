fn run(x: u32) {
    if x > 1 {
        println!("big");
    };
    match x {
        0 => println!("zero"),
        _ => {}
    };
}
