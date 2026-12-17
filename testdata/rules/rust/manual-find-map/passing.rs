fn first_number(items: &[Option<u32>]) {
    let a = items.iter().find_map(|x| *x);
    let b = items.iter().find(|x| x.is_some()).map(|x| x.expect("checked"));
    let c = items.iter().find(|x| x.is_some()).cloned();
    let text = "items.iter().find(|x| x.is_some()).map(|x| x.unwrap())";
    // items.iter().find(|x| x.is_some()).map(|x| x.unwrap())
    let _ = (a, b, c, text);
}
