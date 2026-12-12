fn values(items: Vec<Option<u8>>, results: Vec<Result<u8, String>>) {
    let _: Vec<u8> = items.into_iter().flatten().collect();
    let _: Vec<u8> = results.into_iter().filter(|r| r.is_ok()).map(|r| r.unwrap_or(0)).collect();
    let _: Vec<u8> = vec![1u8].into_iter().filter(|x| *x > 1).map(|x| x + 1).collect();
}

// items.filter(|x| x.is_some()).map(|x| x.unwrap()) in a comment
const NOTE: &str = "items.filter(|x| x.is_some()).map(|x| x.unwrap())";
