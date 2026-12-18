use log::info;

fn run() {
    let user = std::env::args().nth(1).unwrap();
    let shown = user.escape_debug().to_string();
    info!("login by {}", shown);
    let count: u32 = std::env::args().nth(2).unwrap().parse().unwrap();
    info!("count {}", count);
    info!("started");
    let other = String::from("fixed");
    info!("value {}", other);
    println!("{}", user);
}
