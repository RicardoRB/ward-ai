pub fn owned(value: &Option<String>) -> usize {
    if let Some(ref text) = *value {
        text.len()
    } else {
        0
    }
}

pub fn plain(value: Option<&str>) -> usize {
    if let Some(text) = value {
        text.len()
    } else {
        0
    }
}

pub fn exclusive(value: Option<&mut i32>) -> i32 {
    if let Some(ref number) = value {
        **number
    } else {
        0
    }
}

pub fn mutable(mut value: Option<&str>) -> usize {
    if let Some(ref mut text) = value {
        text.len()
    } else {
        0
    }
}

pub fn unknown(value: Option<Missing>) {
    if let Some(ref item) = value {
        item.go();
    }
}
