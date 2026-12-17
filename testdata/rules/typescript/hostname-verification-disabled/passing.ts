import tls from 'node:tls';

export const keepsDefault = { servername: 'example.org' };

export const compares = {
  checkServerIdentity: (host: any, cert: any) => tls.checkServerIdentity(host, cert),
};

export const rejects = {
  checkServerIdentity: function (host: any) {
    return new Error('unexpected host ' + host);
  },
};
// { checkServerIdentity: () => undefined }
const quoted1032 = "{ checkServerIdentity: () => undefined }";
const templated1032 = `{ checkServerIdentity: () => undefined }`; // ward #1032
