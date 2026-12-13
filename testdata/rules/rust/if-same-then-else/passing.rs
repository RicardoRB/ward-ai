fn pick(flag: bool, other: bool) -> u32 {
    let a = if flag { 1 } else { 2 };
    let b = if flag { 2 } else if other { 3 } else { 4 };
    if flag {
    } else {
    }
    a + b
}

fn text() -> &'static str {
    "if flag { 1 } else { 1 }"
}
// if flag { 1 } else { 1 }

fn describe(value: Option<&str>, fallback: &str) -> String {
    if let Some(ref text) = value {
        text.to_string()
    } else {
        fallback.to_string()
    }
}

fn bound(value: Option<u32>, other: u32) -> u32 {
    if other == 0 {
        other + 1
    } else if let Some(other) = value {
        other + 1
    } else {
        other
    }
}
