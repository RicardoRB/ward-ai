fn pick(ready: bool, value: u32) -> Option<u32> {
    if ready { Some(value) } else { None }
}
