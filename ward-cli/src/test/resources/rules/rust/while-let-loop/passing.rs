pub fn not_first(mut it: std::vec::IntoIter<i32>) {
    loop {
        println!("tick");
        let x = match it.next() {
            Some(x) => x,
            None => break,
        };
        drop(x);
    }
}

pub fn returns(mut it: std::vec::IntoIter<i32>) -> i32 {
    loop {
        let x = match it.next() {
            Some(x) => x,
            None => return 0,
        };
        drop(x);
    }
}
