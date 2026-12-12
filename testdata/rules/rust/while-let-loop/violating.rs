pub fn drain(mut stack: Vec<u32>) {
    loop {
        let Some(top) = stack.pop() else { break };
        println!("{top}");
    }
}

pub fn matched(mut stack: Vec<u32>) {
    loop {
        let top = match stack.pop() {
            Some(top) => top,
            None => break,
        };
        println!("{top}");
    }
}

pub fn pending(mut stack: Vec<u32>) {
    loop {
        if let Some(top) = stack.pop() {
            println!("{top}");
        } else {
            break;
        }
    }
}
