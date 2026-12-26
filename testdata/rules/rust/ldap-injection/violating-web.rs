use actix_web::web;

async fn find(ldap: web::Data<LdapConn>, query: web::Query<Lookup>) {
    let filter = format!("(uid={})", query.user);
    ldap.search("dc=example,dc=com", Scope::Subtree, &filter, vec!["cn"]).unwrap();
}
