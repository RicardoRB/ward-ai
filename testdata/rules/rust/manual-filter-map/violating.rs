fn values(items: Vec<Option<u8>>, results: Vec<Result<u8, String>>) {
    let _: Vec<u8> = items.into_iter().filter(|x| x.is_some()).map(|x| x.unwrap()).collect();
    let _: Vec<u8> = results.into_iter().filter(|r| r.is_ok()).map(|r| r.unwrap()).collect();
}
