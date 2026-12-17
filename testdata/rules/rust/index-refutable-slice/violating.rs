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
