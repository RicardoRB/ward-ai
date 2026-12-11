fn show(items: &[u32]) {
    items.iter().for_each(|x| {
        println!("{x}");
    });
}

fn bump(items: &mut [u32]) {
    items.iter_mut().for_each(|x| {
        *x += 1;
    });
}
