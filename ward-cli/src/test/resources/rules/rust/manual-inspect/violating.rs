pub fn first(o: Option<String>) -> Option<String> {
    o.map(|x| {
        println!("{}", x.len());
        x
    })
}
