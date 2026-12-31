fn run(x: u32) {
    if x > 1 {
        println!("big");
    };
    match x {
        0 => println!("zero"),
        _ => {}
    };
}

fn arms(x: u32, seen: &mut u32) {
    match x {
        0 => return,
        _ => *seen = x,
    };
    match x {
        0 => log::info!("zero"),
        _ => handle(x),
    };
    match x {
        0 => handle(x),
        _ => (),
    };
    match x {
        0 => {
            step();
        }
        _ => unreachable!(),
    };
    if ready() {
        handle(x)
    };
    if x > 0 {
        record(x);
    } else {
        handle(x)
    };
    match x {
        0 => note(x),
        _ => handle(x),
    };
}

fn note(_x: u32) {}

fn unsafe_branches(a: bool) {
    if a {
        unsafe {
            f();
        }
    } else {
        unsafe { f() }
    };
}
