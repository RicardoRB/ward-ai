fn done() -> Result<(), String> {
    Ok(())
}

pub fn run(waiting: Option<()>) {
    match done() {
        Ok(_) => {}
        Err(_) => {}
    }
    if let Some(_) = waiting {}
}
