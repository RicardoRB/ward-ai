fn show(items: &[u32]) {
    items.iter().inspect(|x| log(**x)).for_each(drop);
}

fn show_closure(items: &[u32]) {
    items.iter().inspect(|x| log(**x)).for_each(|x| log(*x));
}

fn log(_x: u32) {}
