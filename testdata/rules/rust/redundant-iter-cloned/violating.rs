pub fn total(names: &[String]) -> usize {
    names.iter().cloned().map(|name| name.len()).sum()
}

pub fn how_many(names: &[String]) -> usize {
    names.iter().cloned().count()
}

pub fn any_empty(names: &[String]) -> bool {
    names.iter().cloned().any(|name| name.is_empty())
}
