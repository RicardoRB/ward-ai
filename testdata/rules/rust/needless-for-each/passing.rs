fn show(items: &[u32]) {
    for x in items.iter() {
        println!("{x}");
    }
}

fn short(items: &[u32]) {
    items.iter().for_each(|x| println!("{x}"));
}

fn mapped(items: &[u32]) {
    items.iter().map(|x| x + 1).for_each(|x| {
        println!("{x}");
    });
}

fn text() -> &'static str {
    "v.iter().for_each(|x| { f(x); })"
}
// v.iter().for_each(|x| { f(x); })
