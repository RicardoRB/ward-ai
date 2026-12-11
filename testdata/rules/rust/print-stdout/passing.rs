pub fn show(out: &mut String) {
    out.push_str("hi");
}

#[cfg(test)]
mod tests {
    #[test]
    fn in_test_module() {
        println!("hi");
    }
}

#[test]
fn test_function() {
    println!("hi");
}

#[allow(clippy::print_stdout)]
pub fn allowed() {
    println!("hi");
}

pub mod inner {
    #![expect(clippy::print_stdout)]

    pub fn covered() {
        println!("hi");
    }
}

// println!("hi");
pub const WARD_1032_IN_A_STRING: &str = r##"println!("hi");"##;
