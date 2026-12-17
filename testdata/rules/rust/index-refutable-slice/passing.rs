pub fn whole(items: Option<&[u32]>) -> usize {
    if let Some(slice) = items {
        slice[0] as usize + slice.len()
    } else {
        0
    }
}

pub fn far(items: Option<&[u32]>) -> u32 {
    if let Some(slice) = items {
        slice[5]
    } else {
        0
    }
}

pub fn variable(items: Option<&[u32]>, i: usize) -> u32 {
    if let Some(slice) = items {
        slice[i]
    } else {
        0
    }
}

pub fn vector(items: Option<&Vec<u32>>) -> u32 {
    if let Some(v) = items {
        v[0]
    } else {
        0
    }
}

pub fn array(items: Option<&[u32; 4]>) -> u32 {
    if let Some(a) = items {
        a[0]
    } else {
        0
    }
}

pub fn shadowed(items: Option<&[u32]>) -> u32 {
    if let Some(slice) = items {
        let slice = &slice[1..];
        slice[0]
    } else {
        0
    }
}

pub fn unused(items: Option<&[u32]>) -> bool {
    if let Some(_slice) = items {
        true
    } else {
        false
    }
}

pub fn unknown(items: Option<Unknown>) -> u32 {
    if let Some(slice) = items {
        slice[0]
    } else {
        0
    }
}

pub fn chained_whole(items: Option<&[u32]>, flag: bool) -> usize {
    if let Some(slice) = items && flag {
        slice.len()
    } else {
        0
    }
}

pub fn looped_far(mut items: Vec<Option<&[u32]>>) -> u32 {
    let mut total = 0;
    while let Some(Some(slice)) = items.pop() {
        total += slice[3];
    }
    total
}

pub fn matched_whole(items: Option<&[u32]>) -> usize {
    match items {
        Some(slice) => slice[0] as usize + slice.len(),
        None => 0,
    }
}

pub fn matched_later_use(items: Option<&[u32]>) -> u32 {
    match items {
        Some(slice) if slice.len() > 1 => slice[0],
        _ => 0,
    }
}
