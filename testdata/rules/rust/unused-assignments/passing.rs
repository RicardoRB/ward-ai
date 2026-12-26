pub fn run() -> i32 {
    let mut total = 1;
    total += 2;
    total
}

pub fn flagged() -> bool {
    let mut called = false;
    let mut call = || {
        called = true;
    };
    call();
    called
}

pub fn branches(n: u32) -> (u32, u32) {
    let action;
    if n > 1 {
        action = 1;
    } else {
        action = 2;
    }
    (action, n)
}

pub fn counted(items: &[u32]) -> Vec<String> {
    let mut line_number = 0;
    let mut out = Vec::new();
    for item in items {
        line_number += 1;
        out.push(anyhow::anyhow!("{line_number}: {item}").to_string());
    }
    out
}

pub fn in_closure(n: u32) -> impl Fn() -> u32 {
    move || {
        let action;
        if n > 1 {
            action = 1;
        } else {
            action = 2;
        }
        action
    }
}

pub fn cursor(buf: &[u8]) -> Result<(), String> {
    let mut at = 0;
    loop {
        let rest = &buf[at..];
        if rest.is_empty() {
            break;
        }
        match send(rest) {
            Ok(n) => {
                at += n;
            }
            Err(e) => {
                return Err(e);
            }
        }
    }
    Ok(())
}

pub fn handoff(n: u32) -> Result<(), String> {
    let mut server = make()?;
    let task = spawn(async move {
        for _ in 0..n {
            server.connect().await?;
            let inner = server;
            server = make()?;
            spawn(async move {
                inner.run();
            });
        }
        Ok::<_, String>(())
    });
    Ok(())
}

pub fn keep(flag: bool) {
    let _old;
    if flag {
        _old = make();
    }
}

pub fn closure_reads_outer() -> u32 {
    let mut base = 1;
    base = 2;
    let get = || base + 1;
    get()
}

pub fn closure_shadows() -> u32 {
    let mut x = 1;
    x += 1;
    let c = |x: u32| {
        let y = x;
        y
    };
    c(x)
}

pub fn closure_only_writes() -> bool {
    let mut seen = false;
    let mut mark = || {
        seen = true;
    };
    mark();
    seen
}

pub fn closure_branches() -> impl Fn(bool) -> u32 {
    |flag| {
        let v;
        if flag {
            v = 1;
        } else {
            v = 2;
        }
        v
    }
}

pub fn async_branches(flag: bool) {
    let task = async move {
        let v;
        if flag {
            v = 1;
        } else {
            v = 2;
        }
        v
    };
    spawn(task);
}

pub fn closure_loop() -> impl Fn(&[u32]) -> u32 {
    |items| {
        let mut sum = 0;
        for item in items {
            sum += item;
        }
        sum
    }
}

pub fn let_chain(x: Option<i32>) -> i32 {
    let mut v = 0;
    if let Some(a) = x && a > 1 {
        v = a;
    }
    v
}

pub fn next_iteration(bytes: &[u8]) {
    let mut open = None;
    for &b in bytes {
        if open.is_some() {
            continue;
        }
        if b == b'"' {
            open = Some(b);
        } else {
            open = None;
        }
    }
}

pub fn let_chain_else_if(x: Option<i32>, y: Option<i32>) -> i32 {
    let mut v = 0;
    if x.is_none() {
        return 1;
    } else if let Some(a) = y && a > 1 {
        v = a;
    }
    v
}

pub fn let_chain_leading(flag: bool, x: Option<i32>) -> i32 {
    let mut v = 0;
    if flag && let Some(a) = x {
        v = a;
    }
    v
}

pub fn while_chain(x: Option<i32>) -> i32 {
    let mut v = 0;
    while let Some(a) = x && a > 1 {
        v = a;
    }
    v
}

pub fn two_lets(x: Option<i32>, y: Option<i32>) -> i32 {
    let mut v = 0;
    if let Some(a) = x && let Some(b) = y {
        v = a + b;
    }
    v
}

pub fn loop_next(bytes: &[u8]) {
    let mut open = None;
    for &b in bytes {
        match open {
            Some(_) => continue,
            None => {}
        }
        open = Some(b);
    }
}

pub fn while_next(mut n: u32) {
    let mut last = 0;
    while n > 0 {
        if last > 3 {
            n -= 1;
            continue;
        }
        last = n;
        n -= 1;
    }
}

pub fn labeled(rows: &[Vec<u8>]) {
    let mut prev = None;
    'outer: for row in rows {
        for &b in row {
            if prev == Some(b) {
                continue 'outer;
            }
            prev = Some(b);
        }
        prev = None;
    }
}

pub fn while_let(mut it: impl Iterator<Item = u8>) {
    let mut quote = None;
    while let Some(b) = it.next() {
        if quote.is_some() {
            quote = None;
            continue;
        }
        quote = Some(b);
    }
}

pub fn else_chain(x: Option<i32>) -> i32 {
    let mut v = 0;
    if let Some(a) = x && a > 1 {
        v = a;
    } else if let Some(b) = x && b < 0 {
        v = b;
    }
    v
}

pub fn chain_in_loop(items: &[Option<i32>]) -> i32 {
    let mut best = 0;
    for item in items {
        if let Some(a) = item && *a > best {
            best = *a;
        }
    }
    best
}

pub fn in_loop_let_chain_continue(items: &[Option<i32>]) {
    let mut last = None;
    for item in items {
        if let Some(a) = item && last == Some(*a) {
            continue;
        }
        last = *item;
    }
}

pub fn match_loop(items: &[u8]) {
    let mut state = 0;
    for &b in items {
        state = match (state, b) {
            (0, 1) => 1,
            (s, _) => s,
        };
    }
}

pub fn block_argument(given: Option<u32>, out: &mut Vec<u32>) {
    out.push({
        let mut picked = 0;
        if let Some(n) = given {
            picked = n;
        }
        picked
    });
}

pub fn block_call_argument(given: Option<u32>) {
    record("total", {
        let mut sum = 1;
        if let Some(n) = given {
            sum = n;
        }
        sum
    });
}

pub fn store_through(slot: &mut Option<u32>, ready: bool) {
    let mut found = None;
    if ready {
        found = Some(7);
    }
    *slot = found;
}

pub struct Holder {
    tail: Option<u32>,
}

pub fn store_struct(slot: &mut Holder, ready: bool) {
    let mut tail = None;
    if ready {
        tail = Some(3);
    }
    *slot = Holder { tail };
}

pub fn store_wrapped(slot: &mut Holder, ready: bool) {
    let mut kept = None;
    match ready {
        true => kept = Some(4),
        false => {}
    }
    *slot = Holder { tail: wrap(kept) };
}

impl Holder {
    pub fn reset(&mut self, ready: bool) {
        let mut tail = None;
        if ready {
            tail = Some(1);
        }
        *self = Self { tail };
    }
}

pub fn scan_state(bytes: &[u8], pos: &mut usize) -> usize {
    let mut fresh = true;
    let mut last = None;
    let mut count = 0;
    while let Some(&b) = bytes.get(*pos) {
        if let Some(prev) = last && prev == b {
            *pos += 1;
            continue;
        } else if fresh && b == b' ' {
            count += 1;
        } else if b == b'\n' {
            fresh = true;
        } else {
            fresh = false;
        }
        *pos += 1;
        last = Some(b);
    }
    count
}

pub fn brace_names(text: &str) -> Vec<String> {
    let mut names = Vec::new();
    let mut rest = text;
    while let Some(open) = rest.find('{') {
        let body = &rest[open + 1..];
        let Some(close) = body.find('}') else {
            rest = body;
            continue;
        };
        names.push(body[..close].to_owned());
        rest = &body[close + 1..];
    }
    names
}

pub fn last_present(items: &[Option<u8>]) -> u8 {
    let mut last = 0;
    for item in items {
        let Some(v) = item else {
            last = 0;
            continue;
        };
        last = *v;
    }
    last
}

pub fn guard_of_each_turn(value: Option<u32>) {
    for _ in 0..2 {
        let _guard = if value.is_some() { 1 } else { 2 };
    }
}

pub fn guard_in_a_tuple(value: Option<u32>) -> u32 {
    let mut total = 0;
    while total < 9 {
        let (_guard, size) = if let Some(size) = value {
            (None, size)
        } else {
            let Some((guard, size)) = open() else {
                return total;
            };
            (Some(guard), size)
        };
        total += size;
    }
    total
}

pub fn named_as_unused() {
    let mut _held = make();
    _held = make();
}
