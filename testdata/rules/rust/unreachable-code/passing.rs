pub fn run() -> i32 {
    let x = 2;
    x + 1
}

pub fn selects(mut n: u32) -> u32 {
    loop {
        select! {
            _ = n => break,
            else => n += 1,
        }
    }
    n
}

pub fn serve() {
    spawn(async move {
        loop {
            step().await;
        }

        #[allow(unreachable_code)]
        Ok::<(), String>(())
    });
}

fn helper() {}

pub fn returns() {
    helper();
    println!("x");
}

pub fn arms(c: bool) -> u8 {
    match c {
        true => unreachable!(),
        false => 1,
    }
}

fn never() -> ! {
    loop {}
}

pub fn conditional(c: bool) {
    if c {
        never();
    }
    cleanup();
}

pub fn exits_last(c: bool) {
    cleanup();
    if c {
        std::process::exit(1);
    }
}

pub fn quiet() {
    panic!("boom");
    #[allow(unreachable_code)]
    cleanup();
}

pub fn configured(handle: u8) -> u8 {
    #[cfg(not(feature = "rt"))]
    {
        let _ = handle;
        panic!("runtime disabled");
    }

    #[cfg(feature = "rt")]
    {
        handle + 1
    }
}

pub fn configured_statement(handle: u8) {
    #[cfg(not(feature = "rt"))]
    {
        panic!("runtime disabled");
    }
    #[cfg(feature = "rt")]
    {
        let _ = handle;
    }
    cleanup();
}

pub fn configured_macro() {
    #[cfg(not(unix))]
    unimplemented!("unix only");
    cleanup();
}

pub fn early() -> u8 {
    return 1;

    // the item below is hoisted, so it is declared even after the return
    struct Later(u8);

    impl Later {
        fn get(&self) -> u8 {
            self.0
        }
    }
}

pub fn first_ready() -> u32 {
    let found = loop {
        if let Some(x) = next() {
            break x;
        }
    };
    found
}

pub fn first_ready_then_more() -> u32 {
    let found = loop {
        if let Some(x) = next() {
            break x;
        }
    };
    cleanup();
    found + 1
}

pub fn first_ready_tail() -> u32 {
    loop {
        if ready() {
            break 7;
        }
        step();
    }
}

pub fn first_matching() -> u32 {
    let found = loop {
        match next() {
            Some(x) if x > 1 => break x,
            Some(_) => continue,
            None => {}
        }
        if let Some(y) = next() {
            break y;
        }
    };
    cleanup();
    found
}

pub fn labelled() -> u32 {
    let found = 'outer: loop {
        for item in items() {
            if item > 1 {
                break 'outer item;
            }
        }
    };
    cleanup();
    found
}

pub fn shapes() -> u32 {
    let a = loop {
        if ready() {
            break 1;
        } else if let Some(x) = next() {
            break x;
        } else {
            step();
        }
    };
    let Some(b) = loop {
        match next() {
            Some(x) => {
                break Some(x);
            }
            None => {}
        }
    } else {
        return 0;
    };
    let c = Some(loop {
        if let Some(x) = next() {
            break x;
        }
    });
    let d = loop {
        unsafe {
            if let Some(x) = next() {
                break x;
            }
        }
    };
    let mut e = 0;
    e = loop {
        while let Some(x) = next() {
            if x > 1 {
                break;
            }
        }
        if ready() {
            break 3;
        }
    };
    let f = async {
        loop {
            if let Some(x) = next().await {
                break x;
            }
        }
    };
    let g = || loop {
        if let Some(x) = next() {
            break x;
        }
    };
    let h = loop {
        let Some(x) = next() else {
            continue;
        };
        if x > 1 {
            break x;
        }
    };
    cleanup();
    return loop {
        if let Some(x) = next() {
            break x;
        }
    };
}

pub fn method_on_loop() -> u32 {
    let n = loop {
        if let Some(x) = next() {
            break x;
        }
    }
    .max(1);
    cleanup();
    n
}

impl Reader {
    pub fn read(&mut self) -> Result<Frame, Error> {
        let frame = loop {
            if let Some(Frame { id, .. }) = self.queue.pop_front() {
                break id;
            }
            if let Some(x) = &mut self.slot {
                break x.take();
            }
            if let Some(x) = *self.flag {
                break x;
            }
            if let Ok(x) | Err(x) = self.poll() {
                break x;
            }
            if let Some(x) = self.next()? {
                break x;
            }
            if let [first, .. ] = self.buf[..] {
                break first;
            }
            if let Some(x) = self.next().await? && x > 1 {
                break x;
            }
            if let Some(x) = self.map.get(&key).copied().filter(|v| *v > 1) {
                break x;
            }
            if let Some(x) = self.next() { break x }
            self.wait().await?;
        };
        self.done(frame)
    }
}

pub fn signed_values(a: &i32) -> i32 {
    let found = loop {
        if ready() {
            break -1;
        }
        if let Some(x) = next() {
            break *x;
        }
        if ready() {
            break -*a * 2;
        }
        if ready() {
            break &x;
        }
    };
    cleanup();
    found
}

pub fn leaves_with_a_method_of_a_group(x: u32, y: u32) -> u32 {
    let found = loop {
        break (x).min(y);
    };
    cleanup();
    found
}

pub fn leaves_with_a_field_of_a_group(a: Frame) -> u32 {
    let found = loop {
        break (a).id;
    };
    cleanup();
    found
}

pub fn leaves_with_a_sum(a: u32, b: u32) -> u32 {
    let found = loop {
        break (a) + b;
    };
    cleanup();
    found
}

pub fn leaves_with_a_tuple_field(a: u32, b: u32) -> u32 {
    let found = loop {
        break (a, b).0;
    };
    cleanup();
    found
}

pub fn leaves_with_a_try(a: Option<u32>) -> Option<u32> {
    let found = loop {
        break (a)?;
    };
    cleanup();
    Some(found)
}

pub fn leaves_with_a_cast(a: u8) -> u32 {
    let found = loop {
        break (a) as u32;
    };
    cleanup();
    found
}

pub fn leaves_a_labelled_loop(x: u32, y: u32) -> u32 {
    let found = 'search: loop {
        break 'search (x).max(y);
    };
    cleanup();
    found
}

pub fn leaves_with_the_length_of_an_array(a: u32, b: u32) -> usize {
    let found = loop {
        break [a, b].len();
    };
    cleanup();
    found
}

pub fn leaves_with_an_array(a: u32, b: u32) -> [u32; 2] {
    let found = loop {
        break [a, b];
    };
    cleanup();
    found
}

pub fn leaves_with_a_closure() -> u32 {
    let found = loop {
        break || 1;
    };
    cleanup();
    found()
}

pub fn returns_early_with_a_group(c: bool, x: u32, y: u32) -> u32 {
    if c {
        return (x).min(y);
    }
    if y > 1 {
        return (x) + y;
    }
    if x > 1 {
        return (Frame { id: x }).id;
    }
    cleanup();
    y
}
