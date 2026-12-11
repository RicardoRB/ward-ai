pub fn call() -> u32 {
    let f = || 1;
    f()
}

pub fn parens() -> u32 {
    (1 + 2) * 3
}

// (|| 1)()
pub fn described() -> &'static str {
    "(|| 1)()"
}

pub fn first_home(root: Option<&Path>) -> Option<u32> {
    let size = (|| {
        let home = root?.parent()?;
        Some(home.len())
    })();
    size
}

pub fn guarded(values: &[u32]) -> u32 {
    let total = (|| {
        if values.is_empty() {
            return 0;
        }
        values.iter().sum()
    })();
    total
}
