fn pick(ready: bool, value: u32) -> Option<u32> {
    ready.then_some(value)
}

fn fallible(ready: bool, value: Option<u32>) -> Option<u32> {
    if ready { Some(value?) } else { None }
}

fn early(ready: bool, value: u32) -> Option<u32> {
    if ready { return Some(value); } else { None }
}

fn other(ready: bool, value: u32) -> Option<u32> {
    if ready { None } else { Some(value) }
}

fn text() -> &'static str {
    "if ready { Some(value) } else { None }"
}
// if ready { Some(value) } else { None }
