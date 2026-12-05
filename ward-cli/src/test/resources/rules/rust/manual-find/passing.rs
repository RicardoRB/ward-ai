pub fn changed(v: &[i32]) -> Option<i32> {
    for x in v {
        if *x > 3 {
            return Some(*x + 1);
        }
    }
    None
}

pub fn does_more(v: &[i32]) -> Option<&i32> {
    for x in v {
        if *x > 3 {
            println!("found");
            return Some(x);
        }
    }
    None
}

pub fn other_end(v: &[i32]) -> Option<&i32> {
    for x in v {
        if *x > 3 {
            return Some(x);
        }
    }
    Some(&0)
}
