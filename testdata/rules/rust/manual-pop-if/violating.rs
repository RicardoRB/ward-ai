fn trim(stack: &mut Vec<u32>) {
    if stack.last().is_some_and(|top| *top > 3) {
        stack.pop();
    }
}
