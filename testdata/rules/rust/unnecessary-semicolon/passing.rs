fn run(x: u32) -> u32 {
    if x > 1 {
        println!("big");
    }
    match x {
        0 => println!("zero"),
        _ => {}
    }
    let y = if x > 2 { 1 } else { 2 };
    // if x > 1 { };
    let text = "if x > 1 { };";
    let _ = text;
    y
}

fn configure(builder: &mut Builder, color: Color, set: &mut Set) {
    match color {
        Color::Never => builder.color(false),
        Color::Auto => builder.automatic(),
    };
    for local in [true, false] {
        match local {
            true => set.spawn_local(work()),
            false => set.spawn(work()),
        };
    }
    if local_only() {
        set.spawn_local(work())
    } else {
        set.spawn(work())
    };
}

fn leave(x: u32) -> u32 {
    match x {
        0 => return 1,
        _ => handle(x),
    };
    x
}
