fn compute() -> i32 {
    4
}

pub fn call(o: Option<i32>) -> i32 {
    match o {
        Some(x) => x,
        None => compute(),
    }
}

pub fn changed(o: Option<i32>) -> i32 {
    match o {
        Some(x) => x + 1,
        None => 5,
    }
}

pub fn side_effect(o: Option<i32>) -> i32 {
    match o {
        Some(x) => x,
        None => {
            println!("none");
            5
        }
    }
}
