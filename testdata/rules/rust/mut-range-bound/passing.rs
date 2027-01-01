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

fn own_label(mut n: usize) {
    'turns: for i in 0..n {
        n += i;
        break 'turns;
    }
}

fn returned(mut n: usize) -> usize {
    for _ in 0..n {
        n += 1;
        return n;
    }
    n
}

fn set_and_return_beside_a_closure(items: &[u32]) {
    let mut n = 9;
    for i in 0..n {
        items.iter().for_each(|x| print(x));
        n = 4;
        return;
    }
}
