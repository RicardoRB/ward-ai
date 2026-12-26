pub fn same(text: &str) -> &str {
    text.as_ref()
}

pub fn items(list: &Vec<u8>) -> &Vec<u8> {
    list.as_ref()
}

pub fn clone_option(value: &Option<String>) -> Option<String> {
    value.as_ref().map(Clone::clone)
}

pub fn clone_closure(value: &Option<String>) -> Option<String> {
    value.as_ref().map(|inner| inner.clone())
}
