fn show(items: &[u32]) {
    items.iter().for_each(|x| log(*x));
}

fn watch(items: &[u32]) -> Vec<u32> {
    items.iter().inspect(|x| log(**x)).copied().collect()
}

fn log(_x: u32) {}

fn text() -> &'static str {
    "it.inspect(f).for_each(g)"
}
// it.inspect(f).for_each(g)
