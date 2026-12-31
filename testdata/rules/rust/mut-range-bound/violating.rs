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

fn stays(mut end: usize) {
    for i in 0..end {
        end = i;
        report();
        break;
    }
    for i in 0..end {
        for _ in 0..3 {
            end = i;
            break;
        }
    }
    for i in 0..end {
        if i > 1 {
            end = i;
            break;
        }
        end += 1;
    }
}

fn inner_label(mut n: usize) {
    for i in 0..n {
        'inner: {
            n += i;
            break 'inner;
        }
    }
}

fn named_like_break(mut n: usize) {
    for i in 0..n {
        n += i;
        break_circuit();
    }
}

fn set_in_a_closure(items: &[u32]) {
    let mut n = 9;
    for i in 0..n {
        items.iter().for_each(|x| {
            n = 4;
            return;
        });
    }
}
