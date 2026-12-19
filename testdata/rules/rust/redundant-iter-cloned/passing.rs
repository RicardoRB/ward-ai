pub fn owned(names: &[String]) -> Vec<String> {
    names.iter().cloned().map(|name| name).collect()
}

pub fn consumed(names: &[String]) -> usize {
    names.iter().cloned().map(|name| name.into_bytes().len()).sum()
}

pub fn copies(numbers: &[u32]) -> u32 {
    numbers.iter().cloned().map(|number| number + 1).sum()
}

pub fn changed(names: &[String]) -> usize {
    names.iter().cloned().map(|mut name| { name.push('x'); name.len() }).sum()
}

pub fn borrowed(names: &[String]) -> usize {
    names.iter().map(|name| name.len()).sum()
}

pub fn kept(names: &[String]) -> Vec<String> {
    names.iter().cloned().filter(|name| !name.is_empty()).collect()
}
