struct Point {
    a: i32,
    b: i32,
}

fn check(s1: &Point, s2: &Point) -> bool {
    s1.a < s2.a && s1.a < s2.b
}

fn equal(a: &Point, b: &Point) -> bool {
    a.a == b.a && a.b == b.a
}

fn either(left: &Point, right: &Point) -> bool {
    left.a != right.a || left.b != right.a
}
