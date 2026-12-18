use actix_web::web;

async fn find(ldap: web::Data<LdapConn>, id: web::Path<u64>) {
    let filter = format!("(uidNumber={})", id);
    ldap.search("dc=example,dc=com", Scope::Subtree, &filter, vec!["cn"]).unwrap();
}
