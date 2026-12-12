fn find(package: &Package) {
    let name = std::env::args().nth(1).unwrap();
    let _ = name.len();
    let document = package.as_document();
    sxd_xpath::evaluate_xpath(&document, "//user[@name='admin']").unwrap();
}
