pub fn chained(text: &str) -> usize {
    text.as_ref().len()
}

pub fn from_string(text: &String) -> &str {
    text.as_ref()
}

pub fn owned(text: String) -> usize {
    let view: &str = text.as_ref();
    view.len()
}

pub fn option(value: &Option<String>) -> Option<&String> {
    value.as_ref()
}

pub fn unknown(value: &Missing) -> &Missing {
    value.as_ref()
}

pub fn changed_type(value: &Option<String>) -> Option<usize> {
    value.as_ref().map(|inner| inner.len())
}

pub fn cloned_inner(value: &Option<&String>) -> Option<String> {
    value.as_ref().map(|inner| inner.to_string())
}

pub fn borrowed_result(value: &Option<String>) -> Option<&String> {
    value.as_ref().map(|inner| inner)
}

pub fn plain_clone(value: &Option<String>) -> Option<String> {
    value.clone()
}

pub fn unknown_clone(value: &Option<Missing>) -> Option<Missing> {
    value.as_ref().map(|inner| inner.clone())
}

pub fn clone_result(value: &Result<String, u8>) -> Result<String, &u8> {
    value.as_ref().map(|inner| inner.clone())
}
