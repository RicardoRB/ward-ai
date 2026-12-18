use actix_web::web;

async fn find(package: web::Data<Package>, id: web::Path<u32>) {
    let expression = format!("//user[@id={}]", id);
    let document = package.as_document();
    sxd_xpath::evaluate_xpath(&document, &expression).unwrap();
}
