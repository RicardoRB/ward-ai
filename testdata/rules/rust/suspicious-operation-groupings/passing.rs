struct Point {
    a: i32,
    b: i32,
}

fn check(s1: &Point, s2: &Point) -> bool {
    s1.a < s2.a && s1.b < s2.b
}

fn single(a: &Point, b: &Point) -> bool {
    a.a == b.b
}

fn mixed(a: &Point, b: &Point, ok: bool) -> bool {
    a.a == b.a && ok && a.b == b.a
}
