pub fn total(items: Vec<Option<u32>>) -> u32 {
    let mut sum = 0;
    for item in items {
        if let Some(value) = item {
            sum += value;
        }
    }
    sum
}

pub fn parsed(items: Vec<Result<u32, String>>) -> u32 {
    let mut sum = 0;
    for entry in items.iter() {
        if let Ok(value) = entry {
            sum += value;
        }
    }
    sum
}
