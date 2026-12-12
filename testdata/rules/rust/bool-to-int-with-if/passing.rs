fn same(b: bool) -> u32 {
    if b { 1 } else { 1 }
}

fn other(b: bool) -> u32 {
    if b { 2 } else { 0 }
}

fn pattern(x: Option<u8>) -> u32 {
    if let Some(_) = x { 1 } else { 0 }
}

fn text() -> &'static str {
    "if b { 1 } else { 0 }"
}
// if b { 1 } else { 0 }
