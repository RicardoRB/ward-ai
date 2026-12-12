fn numbered(names: &[String]) {
    for (index, name) in names.iter().enumerate() {
        println!("{index} {name}");
    }
}

fn counted(names: &[String]) {
    let mut index = 1;
    for name in names {
        println!("{index} {name}");
        index += 1;
    }
    let mut step = 0;
    for name in names {
        println!("{name}");
        step += 2;
    }
    let mut other = 0;
    for name in names {
        println!("{name}");
        index += 1;
    }
    let text = "let mut index = 0; for n in v { index += 1; }";
    // let mut index = 0; for n in v { index += 1; }
    let _ = (text, step, other);
    other += 1;
}
