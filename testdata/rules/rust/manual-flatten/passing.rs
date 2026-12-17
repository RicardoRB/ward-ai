pub fn total(items: Vec<Option<u32>>) -> u32 {
    items.into_iter().flatten().sum()
}

pub fn with_else(items: Vec<Option<u32>>) -> u32 {
    let mut sum = 0;
    for item in items {
        if let Some(value) = item {
            sum += value;
        } else {
            sum += 1;
        }
    }
    sum
}

pub fn other_source(items: Vec<Option<u32>>, extra: Option<u32>) -> u32 {
    let mut sum = 0;
    for item in items {
        if let Some(value) = extra {
            sum += value;
        }
        let _ = item;
    }
    sum
}

pub fn more_work(items: Vec<Option<u32>>) -> u32 {
    let mut sum = 0;
    for item in items {
        sum += 1;
        if let Some(value) = item {
            sum += value;
        }
    }
    sum
}

// for item in items { if let Some(v) = item { sum += v; } }
pub fn described() -> &'static str {
    "for item in items { if let Some(v) = item { sum += v; } }"
}
