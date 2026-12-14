fn same_use(p: i32, items: Vec<i32>, flag: Option<i32>) {
    let x = 1;
    let x = x + 1;
    let p = p * 2;
    let y = items.len();
    let y = y.to_string();
    let w = 1;
    {
        let w = w;
    }
    match x {
        x => {}
    }
    let z = 1;
    let _ = 2;
    let q = 3;
    println!("{q}");
    let q = format!("{q}");
}

fn separate(flag: Option<i32>) {
    let first = 1;
    {
        let inner = 2;
    }
    {
        let inner = 3;
    }
    match flag {
        Some(v) => {}
        None => {}
    }
    match flag {
        Some(v) => {}
        None => {}
    }
    for i in 0..2 {}
    for i in 0..3 {}
    let f = |n: i32| n;
    let g = |n: i32| n + 1;
    if let Some(a) = flag {} else if let Some(a) = flag {}
}

const LIMIT: i32 = 1;

fn constants(flag: Option<i32>) {
    match flag {
        Some(LIMIT) => {}
        _ => {}
    }
}
