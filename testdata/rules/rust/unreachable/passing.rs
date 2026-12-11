pub fn never(x: bool) -> i32 {
    match x {
        true => 1,
        false => 0,
    }
}

// _ => unreachable!(),
pub const WARD_1032_IN_A_STRING: &str = r##"_ => unreachable!(),"##;
