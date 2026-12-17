pub fn bump(mut x: i32, y: i32) -> i32 {
    x = y;
    x
}

pub fn banner(f: &mut std::fmt::Formatter<'_>, div: &str, msg: &str) -> std::fmt::Result {
    println!("{div}", div = div);
    write!(f, "{div}\n{msg}", div = div, msg = msg)
}

// x = x;
pub const WARD_1032_IN_A_STRING: &str = r##"x = x;"##;
