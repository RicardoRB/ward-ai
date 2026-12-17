import crypto from 'crypto';

export function random(key: any) {
  const iv = crypto.randomBytes(16);
  return crypto.createCipheriv('aes-256-cbc', key, iv);
}

export function inline(key: any) {
  return crypto.createCipheriv('aes-256-cbc', key, crypto.randomBytes(16));
}
// return crypto.createCipheriv('aes-256-cbc', key, Buffer.alloc(16));
const quoted1032 = "return crypto.createCipheriv('aes-256-cbc', key, Buffer.alloc(16));";
const templated1032 = `return crypto.createCipheriv('aes-256-cbc', key, Buffer.alloc(16));`; // ward #1032
