export async function lookup(req: any, client: any) {
  return client.search('ou=people,dc=example,dc=com', { filter: `(uid=${req.query.user})` });
}

export async function viaVariable(req: any, ldapClient: any) {
  const name = req.body.name;
  const filter = '(cn=' + name + ')';
  return ldapClient.search('dc=example,dc=com', { filter, scope: 'sub' });
}
