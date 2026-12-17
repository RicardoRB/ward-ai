pub fn borrow(value: &Option<String>) -> Option<&String> {
    match *value {
        None => None,
        Some(ref inner) => Some(inner),
    }
}

pub fn borrow_mut(value: &mut Option<String>) -> Option<&mut String> {
    match *value {
        Some(ref mut inner) => Some(inner),
        None => None,
    }
}
