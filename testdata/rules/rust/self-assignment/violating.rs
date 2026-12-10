pub fn keep(mut x: i32) -> i32 {
    x = x;
    x
}

pub fn logged(mut y: i32) -> i32 {
    println!("{}", { y = y; y });
    y
}
