fn size(items: &[u32]) -> usize {
    items.len()
}

fn filtered(items: &[u32]) -> usize {
    items.iter().filter(|x| **x > 1).count()
}

fn text() -> &'static str {
    "v.iter().count()"
}
// v.iter().count()

fn no_len(input: TokenStream, driver: &Driver, dump: &Dump) -> usize {
    let branches = input.into_iter().count();
    let ready = driver.events.iter().count();
    dump.tasks().iter().count() + branches + ready
}

struct Driver {
    events: mio::Events,
}
