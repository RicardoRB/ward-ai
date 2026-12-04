pub fn changed(o: Option<String>) -> Option<String> {
    o.map(|x| {
        println!("{}", x.len());
        x + "!"
    })
}

pub fn shadowed(o: Option<String>) -> Option<usize> {
    o.map(|x| {
        let x = x.len();
        println!("{x}");
        x
    })
}
