fn save() -> Result<(), String> {
    Ok(())
}

fn count() -> u32 {
    1
}

fn flag() -> bool {
    true
}

async fn later() -> u8 {
    1
}

pub async fn run() {
    let _ = count();
    let _kept = save();
    let _ = later();
    let _ = flag();
}
