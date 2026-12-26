#[derive(Clone, Copy)]
pub struct Point {
    pub x: i32,
}

pub fn twice(p: Point, n: u32, r: &i64) -> (Point, u32, i64) {
    (p.clone(), n.clone(), r.clone())
}

pub fn generic<T: Copy>(value: T) -> T {
    value.clone()
}
