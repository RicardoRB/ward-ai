struct Point {
    x: i32,
}

fn lost() {
    Point { x: 1 }.x = 2;
    Point { x: 1 }.x += 2;
}
