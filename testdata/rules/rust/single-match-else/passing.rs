pub fn show(o: Option<u32>) {
    if let Some(v) = o {
        println!("{v}");
    } else {
        println!("none");
    }
}

pub fn quiet(o: Option<u32>) {
    match o {
        Some(v) => println!("{v}"),
        _ => {}
    }
}

pub fn three(o: u32) {
    match o {
        1 => println!("one"),
        2 => println!("two"),
        _ => {
            println!("many");
        }
    }
}

// match o { Some(v) => v, _ => { 1 } }
pub fn described() -> &'static str {
    "match o { Some(v) => v, _ => { 1 } }"
}
