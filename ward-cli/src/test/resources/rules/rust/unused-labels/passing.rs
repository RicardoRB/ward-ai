macro_rules! stop {
    ($label:lifetime) => {
        break $label
    };
}

pub fn spin(n: u32) -> u32 {
    'a: loop {
        break 'a;
    }
    'b: for i in 0..n {
        if i > 1 {
            continue 'b;
        }
    }
    'c: {
        if n > 1 {
            break 'c;
        }
    }
    'd: loop {
        stop!('d);
    }
    let total = 'e: {
        if n > 1 {
            break 'e 1;
        }
        2
    };
    for _ in 0..n {
        break;
    }
    total
}
