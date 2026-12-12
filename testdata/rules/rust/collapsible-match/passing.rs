fn nested(outer: Option<Option<u8>>, other: Option<u8>) -> u8 {
    if let Some(Some(value)) = outer {
        return value;
    }
    if let Some(inner) = outer {
        if let Some(value) = other {
            return value;
        }
        let _ = inner;
    }
    if let Some(inner) = outer {
        if let Some(value) = inner {
            return value;
        } else {
            return 1;
        }
    }
    0
}

// if let Some(inner) = outer { if let Some(value) = inner {} } in a comment
const NOTE: &str = "if let Some(inner) = outer { if let Some(value) = inner {} }";
