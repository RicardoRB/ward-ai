pub fn inside(x: i32) -> bool {
    x >= 1 && x < 10
}

pub fn literal_bounds(x: i32) -> bool {
    x >= 1 && x < 5
}

pub fn const_bounds(x: i32) -> bool {
    x >= LOW && x <= HIGH
}
