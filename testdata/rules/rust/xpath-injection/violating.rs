fn find(package: &Package) {
    let name = std::env::args().nth(1).unwrap();
    let expression = format!("//user[@name='{}']", name);
    let document = package.as_document();
    sxd_xpath::evaluate_xpath(&document, &expression).unwrap();
}
