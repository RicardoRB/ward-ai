#[cfg(test)]
mod tests {
    #[test]
    fn parse_numbers() {}

    fn test_helper() {}

    #[test]
    fn test_() {}

    // #[test] fn test_comment() {}
    const TEXT: &str = "#[test] fn test_text() {}";
}

#[test]
fn test_outside_a_test_module() {}
