pub fn first() {
    for x in [1] {
        println!("{x}");
    }
}

pub fn second(v: i32) {
    for x in &[v] {
        println!("{x}");
    }
}
