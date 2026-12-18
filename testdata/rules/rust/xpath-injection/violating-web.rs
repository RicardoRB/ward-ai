use actix_web::web;

async fn find(package: web::Data<Package>, query: web::Query<Lookup>) {
    let expression = format!("//user[@name='{}']", query.name);
    let document = package.as_document();
    sxd_xpath::evaluate_xpath(&document, &expression).unwrap();
}
