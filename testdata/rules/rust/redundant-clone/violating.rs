pub fn consume(text: String) -> usize {
    text.len()
}

pub fn once(name: String) -> usize {
    consume(name.clone())
}

pub fn twice(label: String) -> usize {
    let first = consume(label.clone());
    first + consume(label.clone())
}

pub fn local() -> usize {
    let items = vec![1, 2, 3];
    let total: usize = items.clone().len();
    total
}

pub fn either(label: String, flag: bool) -> usize {
    if flag {
        consume(label.clone())
    } else {
        consume(label.clone()) + 1
    }
}

pub fn by_arm(label: String, mode: u8) -> usize {
    match mode {
        0 => consume(label.clone()),
        _ => consume(label.clone()) + 2,
    }
}

pub fn per_item(names: &[String]) -> usize {
    let mut total = 0;
    for name in names {
        let owned = name.to_string();
        total += consume(owned.clone());
    }
    total
}

pub fn guarded(label: String, mode: u8) -> usize {
    match mode {
        0 if consume(label.clone()) > 1 => 1,
        _ => consume(label.clone()),
    }
}
