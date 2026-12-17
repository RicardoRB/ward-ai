use std::fmt::Write;

fn show(name: &str) -> String {
    let mut out = String::new();
    println!("Foo={}", 1,);
    eprintln!("{name}",);
    write!(out, "{}", name ,).ok();
    format!("{} {}", name, 2, )
}
