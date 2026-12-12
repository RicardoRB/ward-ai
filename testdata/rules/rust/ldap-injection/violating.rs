fn find(ldap: &mut LdapConn) {
    let user = std::env::args().nth(1).unwrap();
    let filter = format!("(uid={})", user);
    ldap.search("dc=example,dc=com", Scope::Subtree, &filter, vec!["cn"]).unwrap();
}
