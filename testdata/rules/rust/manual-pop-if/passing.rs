fn trim(stack: &mut Vec<u32>, other: &mut Vec<u32>) {
    if stack.last().is_some_and(|top| *top > 3) {
        other.pop();
    }
    if stack.is_empty() {
        stack.pop();
    }
}

// if stack.last().is_some_and(|top| *top > 3) { stack.pop(); } in a comment
const NOTE: &str = "if stack.last().is_some_and(|top| *top > 3) { stack.pop(); }";
