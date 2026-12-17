fn no_else(ready: bool) -> u32 {
    if !ready {
        return 1;
    }
    2
}

fn positive(ready: bool) -> u32 {
    if ready {
        1
    } else {
        2
    }
}

fn else_if(a: u32, b: u32) -> u32 {
    if a == b {
        0
    } else if a != b {
        1
    } else {
        2
    }
}

fn text() -> &'static str {
    "if !x { 1 } else { 2 }"
}
// if !x { 1 } else { 2 }
