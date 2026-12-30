fn shrink(mut end: usize, mut other: usize) {
    for i in 0..end {
        other -= 1;
        let _ = i;
    }
    let mut copy = end;
    for i in 0..end {
        copy -= 1;
        let _ = i;
    }
    while end > 0 {
        end -= 1;
    }
    let text = "end -= 1";
    // end -= 1
    let _ = text;
}

fn leaves(mut end: usize, mut start: usize) {
    for i in 0..end {
        if i > 3 {
            end = i;
            break;
        }
    }
    for i in start..9 {
        start += i;
        break
    }
}
