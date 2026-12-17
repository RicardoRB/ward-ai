pub fn show(a: u8) {
    println!("{} {x}", a, x = 3);
    let _ = format!("{x}", x = 1);
    let _ = format!("{0} {x}", 1, x = 2);
    println!("{:width$}", a, width = 4);
    println!("{{}} {a}");
}

// println!("{}", x = 3);
pub const TEXT: &str = "println!(\"{}\", x = 3);";
