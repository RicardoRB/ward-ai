import crypto from 'crypto';

export function cbc(key: any, iv: any) {
  return crypto.createCipheriv('aes-256-cbc', key, iv);
}
// return crypto.createCipheriv('aes-128-ecb', key, null);
const quoted1032 = "return crypto.createCipheriv('aes-128-ecb', key, null);";
const templated1032 = `return crypto.createCipheriv('aes-128-ecb', key, null);`; // ward #1032
