fn jumps(a: i32, items: &[i32]) -> i32 {
    let ok = a > 1 && return_early();
    if a < 0 {
        return 1;
    }
    for item in items {
        if *item == 0 {
            continue;
        }
    }
    let text = "a + return 1";
    // a + return 1
    let _ = text;
    ok as i32 + pick(1, a) + helper(|| return_early())
}

fn first_ready() -> u32 {
    let found = loop {
        if let Some(x) = next() {
            break x;
        }
    };
    found
}

fn first_even() -> u32 {
    let found = loop {
        if ready() {
            break 7;
        }
        step();
    };
    let other = loop {
        match next() {
            Some(x) if x > 1 => break x,
            _ => {}
        }
        if let Some(y) = next() {
            break y;
        }
    };
    found + other
}

fn labelled() -> u32 {
    'outer: loop {
        if let Some(x) = next() {
            break 'outer x;
        }
    }
}

fn jump_values(items: &[i32]) -> i32 {
    let a = loop {
        if ready() {
            break -1;
        }
        if let Some(x) = next() {
            break *x;
        }
        if let Some(x) = next() {
            break &x;
        }
        if ready() {
            break !flag();
        }
        if ready() {
            break (1, 2);
        }
        if ready() {
            break x as i32;
        }
        if ready() {
            break x + 1;
        }
        if ready() {
            break Some(x)?;
        }
        if ready() {
            break x.y;
        }
        if ready() {
            break { 1 };
        }
        if ready() {
            break Foo { x: 1 };
        }
    };
    a
}

fn after_block(counter: &mut u32, items: &mut [u32]) -> u32 {
    let found = loop {
        if let Some(x) = next() {
            break x;
        }
        *counter += 1;
    };
    let other = loop {
        if ready() {
            break found;
        }
        (counter, items) = (items.len() as u32, items);
    };
    let third = loop {
        if ready() {
            break found;
        }
        -1;
    };
    let fourth = loop {
        if ready() {
            break found;
        }
        &counter;
    };
    let fifth = loop {
        if ready() {
            break found;
        }
        [1, 2][0];
    };
    found + other + third + fourth + fifth
}

fn binary_values(a: u32, b: u32) -> bool {
    loop {
        if ready() {
            break a == b;
        }
        if ready() {
            break a < b;
        }
        if ready() {
            break a && b;
        }
        if ready() {
            break a || b;
        }
        if ready() {
            break a | b;
        }
        if ready() {
            break a & b;
        }
        if ready() {
            break a ^ b;
        }
        if ready() {
            break a << 1;
        }
        if ready() {
            break a % 2;
        }
        if ready() {
            break a / 2;
        }
        if ready() {
            break a - b;
        }
        if ready() {
            break a * b;
        }
        if ready() {
            return a != b;
        }
        if ready() {
            return a > b && b > 1;
        }
        if let Some(x) = next() {
            continue;
        }
    }
}

fn returned_values(a: &i32, items: &[i32]) -> i32 {
    if items.is_empty() {
        return -1;
    }
    if items.len() == 1 {
        return *a;
    }
    if items.len() == 2 {
        return -a.abs() + 1;
    }
    for item in items {
        if *item > 1 {
            break;
        }
    }
    let found = 'outer: loop {
        if ready() {
            break 'outer -*a * 2;
        }
        if ready() {
            break -1 + 2 - 3;
        }
        if ready() {
            break *a == 1;
        }
    };
    found
}
