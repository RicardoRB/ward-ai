pub fn run() -> i32 {
    return 1;
    let x = 2;
    x
}

pub fn serve() {
    spawn(async move {
        loop {
            step().await;
        }

        Ok::<(), String>(())
    });
}

pub fn quits() {
    std::process::exit(1);
    println!("x");
}

pub fn fails() {
    panic!("boom");
    let after = 1;
}

pub fn stub() -> u8 {
    todo!();
    1
}

fn never() -> ! {
    loop {}
}

pub fn calls_never() {
    never();
    cleanup();
}

pub fn stops(code: i32) {
    if code > 0 {
        process::abort();
        cleanup();
    }
}

pub fn configured_fails() {
    #[cfg(unix)]
    {
        panic!("boom");
        let after = 1;
    }
}

pub fn loops_for_ever() -> i32 {
    let found = loop {
        if ready() {
            continue;
        }
        step();
    };
    found
}

pub fn breaks_with_a_value(a: &i32) -> i32 {
    let found = loop {
        break -*a;
        step();
    };
    found
}

pub fn steps_after_a_break(x: u32, y: u32) -> u32 {
    loop {
        break (x).min(y);
        step();
    }
}

pub fn steps_after_a_return(x: u32, y: u32) -> u32 {
    return (x).min(y);
    cleanup();
}
