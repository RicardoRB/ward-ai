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
