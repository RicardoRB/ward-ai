pub fn name() -> String {
    "ward".to_string()
}

pub fn inline(x: u32) -> String {
    let s = format!("{x}");
    s
}

pub fn argument(x: u32) -> String {
    format!("{}", x)
}

// format!("ward")
pub const WARD_1032_IN_A_STRING: &str = r##"format!("ward")"##;
