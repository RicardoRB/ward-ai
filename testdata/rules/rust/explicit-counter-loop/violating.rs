fn numbered(names: &[String]) {
    let mut index = 0;
    for name in names {
        println!("{index} {name}");
        index += 1;
    }
}

fn typed(names: &[String]) {
    let mut count: usize = 0;
    for name in names {
        println!("{count} {name}");
        count += 1;
    }
}
