fn find(ldap: &mut LdapConn) {
    let user = std::env::args().nth(1).unwrap();
    let _ = user.len();
    ldap.search("dc=example,dc=com", Scope::Subtree, "(uid=admin)", vec!["cn"]).unwrap();
}
