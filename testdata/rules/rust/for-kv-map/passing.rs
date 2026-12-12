use std::collections::HashMap;

pub struct Table {
    rows: Vec<(u32, String)>,
}

impl Table {
    pub fn texts(&self) -> usize {
        let mut count = 0;
        for (_, text) in &self.rows {
            count += text.len();
        }
        count
    }
}

pub fn values(m: &HashMap<u32, u32>) -> u32 {
    let mut sum = 0;
    for v in m.values() {
        sum += v;
    }
    for (k, v) in m {
        sum += k + v;
    }
    sum
}

pub fn pairs(items: &[(u32, u32)], unknown: &Slab) -> u32 {
    let mut sum = 0;
    for (_, v) in items.iter() {
        sum += v;
    }
    for (k, _) in unknown.iter() {
        sum += k;
    }
    for (_, v) in TABLE.iter() {
        sum += v;
    }
    sum
}

// for (_, v) in m.iter() {}
pub fn described() -> &'static str {
    "for (_, v) in m.iter() {}"
}
