pub fn two() {
    for x in [1, 2] {
        println!("{x}");
    }
}

pub fn empty() {
    for x in [] as [i32; 0] {
        println!("{x}");
    }
}
