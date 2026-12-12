import { Filter } from 'ldapts';

export async function escaped(req: any, client: any) {
  const filter = `(uid=${Filter.escape(req.query.user)})`;
  return client.search('ou=people,dc=example,dc=com', { filter });
}

export async function fixed(client: any) {
  return client.search('dc=example,dc=com', { filter: '(objectClass=person)' });
}

// client.search('dc=example', { filter: `(uid=${req.query.user})` });
const quoted1032 = "client.search('dc=example', { filter: `(uid=${req.query.user})` });";
const templated1032 = `client.search('dc=example', { filter: '(uid=${req.query.user})' });`; // ward #1032
