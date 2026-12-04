pub fn a(x: bool) {
    assert!(x, "x must hold");
}

pub fn b(x: u32) {
    assert_eq!(x, 1, "x is {}", x);
}

pub fn c(x: bool) -> bool {
    matches!(x, true)
}

#[cfg(test)]
mod tests {
    fn k(x: bool) {
        assert!(x);
    }
}

#[test]
fn z() {
    assert!(true);
}

pub fn d() {
    println!("{}", 1);
}
