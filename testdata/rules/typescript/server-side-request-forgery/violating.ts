export function direct(req: any) {
  return fetch(req.query.url);
}

export async function propagated(req: any, axios: any) {
  const host = req.query.host;
  const address = 'http://' + host + '/status';
  return axios.get(address);
}

// A value that another function of the file returns is followed.
export function crossFunction(req: any) {
  const address = read(req);
  return fetch(address);
}

function read(req: any) {
  return req.query.url;
}

// The global fetch, reached through a global object, still requests the address.
export function viaGlobalThis(req: any) {
  return globalThis.fetch(req.query.url);
}

export function viaSelf(req: any) {
  return self.fetch(req.query.url);
}
