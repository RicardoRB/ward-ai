fn some() -> u32 {
    Some(1).unwrap()
}

fn ok() -> u32 {
    Ok::<u32, String>(2).expect("never fails")
}

fn err() -> String {
    Err::<u32, String>("x".to_string()).unwrap_err()
}
