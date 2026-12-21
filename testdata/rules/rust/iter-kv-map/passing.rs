use std::collections::HashMap;

fn parts(map: HashMap<String, u32>) -> usize {
    let keys: Vec<&String> = map.keys().collect();
    let pairs: Vec<(&String, u32)> = map.iter().map(|(k, v)| (k, v + 1)).collect();
    let both: Vec<usize> = map.iter().map(|(k, _)| k.len() + 1).collect();
    let note = "map.iter().map(|(k, _)| k)";
    // map.iter().map(|(k, _)| k)
    keys.len() + pairs.len() + both.len() + note.len()
}

struct Rows {
    pairs: Vec<(String, u32)>,
}

impl Rows {
    fn values(&self) -> Vec<&u32> {
        self.pairs.iter().map(|(_, v)| v).collect()
    }
}

fn tuples(pairs: Vec<(String, u32)>, slice: &[(u32, u32)]) -> usize {
    let names: Vec<&String> = pairs.iter().map(|(k, _)| k).collect();
    let numbers: Vec<&u32> = pairs.iter().map(|(_, v)| v).collect();
    let right: Vec<&u32> = slice.iter().map(|(_, v)| v).collect();
    let owned: Vec<u32> = slice.to_vec().into_iter().map(|(a, _)| a).collect();
    names.len() + numbers.len() + right.len() + owned.len()
}

fn local() -> usize {
    let rows: Vec<(u32, u32)> = Vec::new();
    let made = vec![(1_u32, 2_u32)];
    let a: Vec<&u32> = rows.iter().map(|(_, v)| v).collect();
    let b: Vec<&u32> = made.iter().map(|(_, v)| v).collect();
    a.len() + b.len()
}

fn unknown(source: &Source) -> usize {
    let found = source.entries().iter().map(|(_, v)| v).count();
    let other = source.iter().map(|(k, _)| k).count();
    found + other
}
