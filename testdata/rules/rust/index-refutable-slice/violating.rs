pub fn first(items: Option<&[u32]>) -> u32 {
    if let Some(slice) = items {
        slice[0] + 1
    } else {
        0
    }
}

pub fn pair(items: Option<&[u32]>) -> u32 {
    if let Some(s) = items {
        s[0] + s[1]
    } else {
        0
    }
}

pub fn third(items: Result<&[u8], ()>) -> u8 {
    if let Ok(bytes) = items {
        let last = bytes[2];
        last
    } else {
        0
    }
}

pub fn shown(items: Option<&[u32]>) {
    if let Some(slice) = items {
        println!("{}", slice[0]);
    }
}

pub fn chained(items: Option<&[u32]>, flag: bool) -> u32 {
    if let Some(slice) = items && flag {
        slice[0]
    } else {
        0
    }
}

pub fn looped(mut items: Vec<Option<&[u32]>>) -> u32 {
    let mut total = 0;
    while let Some(Some(slice)) = items.pop() {
        total += slice[0];
    }
    total
}

pub fn matched(items: Option<&[u32]>) -> u32 {
    match items {
        Some(slice) => slice[0] + slice[1],
        None => 0,
    }
}
