use std::fmt::Write;

pub fn show(value: f64, out: &mut String) {
    println!("{}", value);
    println!("{:.2}", value);
    println!("{:.*}", 2, value);
    println!("{:.prec$}", value, prec = 3);
    println!("{{:.}}");
    println!("{{:.}} {}", value);
    let text = format!("{value:.1}");
    write!(out, "{:5}", text).unwrap();
    println!("{:?}", value);
    println!("{:>8.3}", value);
}

pub fn arguments(out: &mut String, text: &str) {
    println!("{}", format_args!("{}", 1));
    println!("padded: {:5}", format!("{}", 1));
    println!("{:5} {}", text, format_args!("x"));
    println!("{} {:5}", format_args!("x"), text);
    write!(out, "{:>8}", text).unwrap();
    println!("{:?}", format_args!("{}", 1));
}
