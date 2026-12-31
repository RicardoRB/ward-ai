pub fn run(cond: bool) {
    'outer: for _ in 0..3 {
        continue 'outer;
    }
    'block: {
        if cond {
            break 'block;
        }
    }
    // 'unused: loop {}
    let _ = "'unused: loop {}";
}

pub fn deliberately_unnamed() {
    '_search: loop {
        break;
    }
}
