fn doubled() -> Option<u32> {
    Some(4).map(|x| x * 2)
}

fn parsed() -> Result<u32, String> {
    Ok::<u32, String>(4).map(|x| x * 2)
}

fn wrapped() -> Result<u32, u32> {
    Err(4).map_err(|e: u32| e + 1)
}

fn none() -> Option<u32> {
    None.map(|x: u32| x + 1)
}
