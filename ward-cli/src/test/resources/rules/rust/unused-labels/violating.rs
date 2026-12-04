pub fn spin(n: u32) -> u32 {
    'a: loop {
        break;
    }
    'c: while n > 100 {
        'd: for _ in 0..n {
            continue 'c;
        }
    }
    'e: {}
    let total = 'f: {
        if n > 1 {
            break 'f 1;
        }
        2
    };
    total
}
