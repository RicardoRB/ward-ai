fn done() -> Result<(), String> {
    Ok(())
}

fn number() -> Result<u32, String> {
    Ok(1)
}

pub fn run(waiting: Option<()>) {
    let _ = done();
    match done() {
        Ok(()) => {}
        Err(_) => {}
    }
    match number() {
        Ok(_) => {}
        Err(_) => {}
    }
    if let Some(()) = waiting {}
    let _ = waiting;
}

pub fn ignores(_: ()) {}

pub fn pair(value: (u8, bool)) -> u8 {
    let (count, _) = value;
    count
}
