pub fn second_of_slice(v: &[i32]) -> Option<&i32> {
    v.iter().skip(1).next()
}

pub fn second_char(s: &str) -> Option<char> {
    s.chars().skip(1).next()
}

pub fn after_a_count(v: Vec<u8>, n: usize) -> Option<u8> {
    v.into_iter().skip(n).next()
}

pub fn through_a_local(s: &str) -> Option<&str> {
    let mut lines = s.lines();
    lines.by_ref().skip(2).next()
}
