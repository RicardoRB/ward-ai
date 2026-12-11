pub fn once(name: &str) {
    for item in [name] {
        println!("{item}");
    }
}

pub fn once_ref(name: u32) {
    for item in &[name] {
        println!("{item}");
    }
}
