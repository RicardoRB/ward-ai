pub fn total(v: &[u32]) -> u32 {
    let mut sum = 0;
    for item in v {
        sum += item;
    }
    sum
}

// for i in 0..v.len() { sum += v[i]; }
pub fn described() -> &'static str {
    "for i in 0..v.len() { sum += v[i]; }"
}

fn mirrored(tokens: &mut Vec<u32>) {
    for i in 0..tokens.len() {
        tokens[i] = 1;
        tokens[tokens.len() - 1 - i] = 2;
    }
}

fn copied(path: &mut Cow<'_, [u8]>) {
    for i in 0..path.len() {
        if path[i] == b'\\' {
            path.to_mut()[i] = b'/';
        }
    }
}
