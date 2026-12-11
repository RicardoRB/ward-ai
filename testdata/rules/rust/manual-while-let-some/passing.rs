pub fn drain(mut stack: Vec<u32>) -> u32 {
    let mut sum = 0;
    while let Some(top) = stack.pop() {
        sum += top;
    }
    sum
}

pub fn peeking(mut stack: Vec<u32>) -> u32 {
    let mut sum = 0;
    while !stack.is_empty() {
        sum += stack.len() as u32;
        let top = stack.pop().unwrap();
        sum += top;
    }
    sum
}

// while !stack.is_empty() { let top = stack.pop().unwrap(); }
pub fn described() -> &'static str {
    "while !stack.is_empty() { let top = stack.pop().unwrap(); }"
}
