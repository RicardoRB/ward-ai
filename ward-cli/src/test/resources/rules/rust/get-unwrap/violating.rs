pub fn first(v: &[i32], w: Vec<i32>) -> i32 {
    *v.get(1).unwrap() + *w.get(2).unwrap()
}

pub fn second(mut w: Vec<i32>) {
    *w.get_mut(1).unwrap() += 1;
}

pub fn third(i: usize, w: Vec<i32>) -> i32 {
    *w.get(i).unwrap()
}
