import crypto from 'crypto';

export function strong() {
  return crypto.generateKeyPairSync('rsa', { modulusLength: 3072 });
}
// return crypto.generateKeyPairSync('rsa', { modulusLength: 1024 });
const quoted1032 = "return crypto.generateKeyPairSync('rsa', { modulusLength: 1024 });";
const templated1032 = `return crypto.generateKeyPairSync('rsa', { modulusLength: 1024 });`; // ward #1032
