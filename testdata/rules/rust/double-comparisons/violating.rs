fn le(a: u32, b: u32) -> bool {
    a == b || a < b
}

fn ge(a: u32, b: u32) -> bool {
    a == b || a > b
}

fn ne(a: u32, b: u32) -> bool {
    a < b || a > b
}

fn lt(a: u32, b: u32) -> bool {
    a <= b && a != b
}

fn gt(a: u32, b: u32) -> bool {
    a >= b && a != b
}

fn eq(a: u32, b: u32) -> bool {
    a <= b && a >= b
}
