pub fn drain(mut stack: Vec<u32>) {
    while let Some(top) = stack.pop() {
        println!("{top}");
    }
}

pub fn ticks(mut count: u32) {
    loop {
        count += 1;
        if count > 3 {
            break;
        }
    }
}

pub fn later(mut stack: Vec<u32>) {
    loop {
        println!("tick");
        let Some(top) = stack.pop() else { break };
        println!("{top}");
    }
}

// loop { let Some(top) = stack.pop() else { break }; }
pub fn described() -> &'static str {
    "loop { let Some(top) = stack.pop() else { break }; }"
}
