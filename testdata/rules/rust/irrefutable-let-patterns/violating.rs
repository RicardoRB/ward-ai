pub fn bind(a: u32) -> u32 {
    if let x = a {
        return x;
    }
    if let _ = a {
        return 0;
    }
    a
}
