fn first_number(items: &[Option<u32>], texts: &[Result<u32, String>]) {
    let a = items.iter().find(|x| x.is_some()).map(|x| x.unwrap());
    let b = texts.iter().find(|r| r.is_ok()).map(|r| r.unwrap());
    let _ = (a, b);
}
