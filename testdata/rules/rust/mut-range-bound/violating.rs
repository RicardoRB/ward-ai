fn shrink(mut end: usize, mut start: usize) {
    for i in 0..end {
        end -= 1;
        let _ = i;
    }
    for i in start..=10 {
        start = start + 1;
        let _ = i;
    }
    for i in 0..end {
        if i > 3 {
            end = 2;
        }
    }
}
