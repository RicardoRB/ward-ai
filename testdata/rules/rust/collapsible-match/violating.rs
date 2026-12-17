fn nested(outer: Option<Option<u8>>) -> u8 {
    if let Some(inner) = outer {
        if let Some(value) = inner {
            return value;
        }
    }
    0
}
