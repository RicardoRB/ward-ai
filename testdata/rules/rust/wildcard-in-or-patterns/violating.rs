pub fn name(n: u32) -> &'static str {
    match n {
        1 | _ => "other",
    }
}

pub fn name_back(n: u32) -> &'static str {
    match n {
        _ | 2 => "other",
    }
}
