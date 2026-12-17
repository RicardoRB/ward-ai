pub fn name(value: Option<&str>) -> Option<&str> {
    value.as_deref()
}

pub fn bytes(value: Option<&[u8]>) -> Option<&[u8]> {
    value.as_deref()
}

pub fn last(values: &mut Vec<Option<&mut i32>>) -> Option<&mut i32> {
    values.pop().unwrap().as_deref_mut()
}

pub fn string(value: Option<&String>) -> Option<&String> {
    value.as_deref()
}
