fn save() -> Result<(), String> {
    Ok(())
}

pub fn run() {
    let _ = save();
    let _ = save().is_ok();
}
