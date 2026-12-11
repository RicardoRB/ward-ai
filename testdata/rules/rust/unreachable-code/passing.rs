pub fn run() -> i32 {
    let x = 2;
    return x;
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
