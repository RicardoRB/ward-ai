import crypto from 'crypto';

export function gcm(key: any, iv: any) {
  return crypto.createCipheriv('aes-256-gcm', key, iv);
}
// return crypto.createCipheriv('des-ede3-cbc', key, iv);
const quoted1032 = "return crypto.createCipheriv('des-ede3-cbc', key, iv);";
const templated1032 = `return crypto.createCipheriv('des-ede3-cbc', key, iv);`; // ward #1032
