use std::io;

fn read_number() -> i32 {
    let mut text = String::new();
    io::stdin().read_line(&mut text).unwrap();
    text.parse().unwrap()
}

fn read_float() -> f64 {
    let mut line = String::new();
    io::stdin().read_line(&mut line).expect("input");
    let value = line.parse::<f64>().expect("a number");
    value
}
