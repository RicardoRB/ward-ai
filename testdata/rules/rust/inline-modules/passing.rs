mod helpers;

#[cfg(test)]
mod tests {
    #[test]
    fn works() {}
}

// mod helpers { }
pub fn described() -> &'static str {
    "mod helpers { }"
}
