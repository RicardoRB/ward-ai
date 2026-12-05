pub fn option_with_default(o: Option<i32>) -> i32 {
    o.map(|x| x + 1).unwrap_or(0)
}

pub fn option_with_closure(o: Option<i32>) -> i32 {
    o.map(|x| x + 1).unwrap_or_else(|| 0)
}

pub fn result_with_default(r: Result<i32, String>) -> i32 {
    r.map(|x| x + 1).unwrap_or(0)
}

pub fn result_with_closure(r: Result<i32, String>) -> i32 {
    r.map(|x| x + 1).unwrap_or_else(|_| 0)
}

pub fn through_a_field(holder: Holder) -> usize {
    holder.name.map(|n| n.len()).unwrap_or(0)
}

pub struct Holder {
    name: Option<String>,
}
