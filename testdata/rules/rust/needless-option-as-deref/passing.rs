pub fn owned(value: &Option<String>) -> Option<&str> {
    value.as_deref()
}

pub fn strings(value: Option<&String>) -> Option<&str> {
    value.map(String::as_str)
}

pub fn boxed(value: &Option<Box<i32>>) -> Option<&i32> {
    value.as_deref()
}

pub fn reborrow(value: Option<&mut i32>) -> Option<&mut i32> {
    value.as_deref_mut()
}

pub fn unknown(value: Option<Missing>) -> Option<Missing> {
    value.as_deref()
}
