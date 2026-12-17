pub fn drain(mut stack: Vec<u32>) -> u32 {
    let mut sum = 0;
    while !stack.is_empty() {
        let top = stack.pop().unwrap();
        sum += top;
    }
    sum
}
