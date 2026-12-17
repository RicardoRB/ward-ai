use std::fmt::Write;

pub fn show(value: f64, out: &mut String) {
    println!("{:.}", value);
    let text = format!("value {:.} and more", value);
    let named = format!("{value:.}");
    write!(out, "{:.}", value).unwrap();
    writeln!(out, "{{}} {:.}", value).unwrap();
    println!("{} {:.}", text, named);
}

pub fn arguments(out: &mut String) {
    println!("not padded: {:5}", format_args!("{}", 1));
    let text = format!("{:>8.3}", format_args!("x"));
    write!(out, "{:4}", format_args!("y")).unwrap();
}
